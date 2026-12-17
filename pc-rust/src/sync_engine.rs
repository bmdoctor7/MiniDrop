use crate::config::AppConfig;
use crate::model::{
    AckRequest, Direction, ItemKind, PushResponse, PushTextRequest, SyncItemDto, SyncStatus,
    TransferItem, UploadChunkResponse, UploadInitRequest, UploadInitResponse,
};
use crate::store::{
    compute_file_sha256, move_file_cross_device, sanitize_filename, unique_file_path, Store,
};
use chrono::Utc;
use futures_util::StreamExt;
use reqwest::{Body, Client, StatusCode};
use serde::Deserialize;
use std::path::Path;
use tokio::fs::{File, OpenOptions};
use tokio::io::{AsyncReadExt, AsyncSeekExt, AsyncWriteExt};

#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct SyncSummary {
    pub pulled: usize,
    pub pushed: usize,
}

#[derive(Deserialize)]
struct ConflictResponse {
    expected_offset: u64,
}

async fn resumable_download_file(
    client: &Client,
    store: &Store,
    base: &str,
    token: &str,
    dto: &SyncItemDto,
) -> Result<(std::path::PathBuf, u64, String), String> {
    let file_name = dto
        .file_name
        .clone()
        .unwrap_or_else(|| format!("{}.bin", dto.id));
    let safe_name = sanitize_filename(&file_name);
    let part_path = store.uploads_dir().join(format!("dl_{}.part", dto.id));
    let existing = tokio::fs::metadata(&part_path)
        .await
        .map(|m| m.len())
        .unwrap_or(0);

    let file_url = format!("{base}/api/v1/files/{}", dto.id);
    let mut req = client.get(&file_url).header("X-MiniDrop-Token", token);
    if existing > 0 {
        req = req.header("Range", format!("bytes={existing}-"));
    }

    let resp = req
        .send()
        .await
        .map_err(|e| format!("Failed to download file {}: {e}", dto.id))?;

    if resp.status() != StatusCode::RANGE_NOT_SATISFIABLE {
        if !resp.status().is_success() {
            return Err(format!("File download failed with HTTP {}", resp.status()));
        }
        let append = resp.status() == StatusCode::PARTIAL_CONTENT && existing > 0;
        let mut out = if append {
            OpenOptions::new()
                .write(true)
                .append(true)
                .open(&part_path)
                .await
                .map_err(|e| format!("Open part file failed: {e}"))?
        } else {
            File::create(&part_path)
                .await
                .map_err(|e| format!("Create part file failed: {e}"))?
        };

        let mut stream = resp.bytes_stream();
        while let Some(chunk_res) = stream.next().await {
            let chunk = chunk_res.map_err(|e| format!("Download stream error: {e}"))?;
            out.write_all(&chunk)
                .await
                .map_err(|e| format!("Write part file error: {e}"))?;
        }
        out.flush()
            .await
            .map_err(|e| format!("Flush part file error: {e}"))?;
    }

    let actual_size = tokio::fs::metadata(&part_path)
        .await
        .map_err(|e| format!("Part file metadata error: {e}"))?
        .len();
    let actual_sha = compute_file_sha256(&part_path)
        .await
        .map_err(|e| format!("SHA-256 compute error: {e}"))?;

    if let Some(ref expected) = dto.sha256 {
        let exp_norm = expected.trim().to_lowercase();
        if !exp_norm.is_empty() && exp_norm != actual_sha {
            let _ = tokio::fs::remove_file(&part_path).await;
            return Err(format!(
                "SHA-256 mismatch: expected {exp_norm}, got {actual_sha}"
            ));
        }
    }

    let final_path = unique_file_path(&store.received_dir(), &safe_name);
    move_file_cross_device(&part_path, &final_path)
        .await
        .map_err(|e| format!("Failed to finalize downloaded file: {e}"))?;
    Ok((final_path, actual_size, actual_sha))
}

async fn resumable_upload_file(
    client: &Client,
    base: &str,
    token: &str,
    item: &TransferItem,
    local_path: &Path,
) -> Result<(), String> {
    let total_size = tokio::fs::metadata(local_path)
        .await
        .map_err(|e| format!("Failed to stat outbox file {}: {e}", local_path.display()))?
        .len();
    let file_name = item
        .file_name
        .clone()
        .unwrap_or_else(|| "file.bin".to_string());

    let init_resp = client
        .post(format!("{base}/api/v1/sync/upload/init"))
        .header("X-MiniDrop-Token", token)
        .json(&UploadInitRequest {
            id: item.id.clone(),
            sender_id: item.sender_id.clone(),
            sender_name: item.sender_name.clone(),
            file_name,
            file_size: total_size,
            sha256: item.sha256.clone(),
            mime_type: item.mime_type.clone(),
            created_at: Some(item.created_at.clone()),
        })
        .send()
        .await
        .map_err(|e| format!("Upload init failed: {e}"))?;

    if !init_resp.status().is_success() {
        return Err(format!("Upload init HTTP {}", init_resp.status()));
    }
    let init_data: UploadInitResponse = init_resp
        .json()
        .await
        .map_err(|e| format!("Invalid upload init JSON: {e}"))?;

    if init_data.already_completed {
        return Ok(());
    }

    let mut offset = init_data.offset;
    let chunk_size = init_data.chunk_size.max(64 * 1024) as usize;
    let mut file = File::open(local_path)
        .await
        .map_err(|e| format!("Failed to open outbox file: {e}"))?;

    while offset < total_size {
        file.seek(std::io::SeekFrom::Start(offset))
            .await
            .map_err(|e| format!("File seek failed: {e}"))?;
        let remaining = (total_size - offset) as usize;
        let to_read = remaining.min(chunk_size);
        let mut buf = vec![0u8; to_read];
        file.read_exact(&mut buf)
            .await
            .map_err(|e| format!("File read failed: {e}"))?;

        let put_url = format!("{base}/api/v1/sync/upload/{}?offset={offset}", item.id);
        let put_resp = client
            .put(&put_url)
            .header("X-MiniDrop-Token", token)
            .header("Content-Type", "application/octet-stream")
            .body(Body::from(buf))
            .send()
            .await
            .map_err(|e| format!("Upload chunk failed: {e}"))?;

        if put_resp.status() == StatusCode::CONFLICT {
            let conflict: ConflictResponse = put_resp
                .json()
                .await
                .map_err(|e| format!("Invalid 409 JSON: {e}"))?;
            offset = conflict.expected_offset;
            continue;
        }
        if !put_resp.status().is_success() {
            return Err(format!("Upload chunk HTTP {}", put_resp.status()));
        }
        let chunk_ack: UploadChunkResponse = put_resp
            .json()
            .await
            .map_err(|e| format!("Invalid upload chunk JSON: {e}"))?;
        offset = chunk_ack.offset;
    }

    let comp_resp = client
        .post(format!("{base}/api/v1/sync/upload/{}/complete", item.id))
        .header("X-MiniDrop-Token", token)
        .send()
        .await
        .map_err(|e| format!("Upload complete failed: {e}"))?;
    if !comp_resp.status().is_success() {
        return Err(format!("Upload complete HTTP {}", comp_resp.status()));
    }
    let parsed: PushResponse = comp_resp
        .json()
        .await
        .map_err(|e| format!("Invalid upload complete JSON: {e}"))?;
    if !parsed.ok {
        return Err("Upload complete rejected by peer".to_string());
    }
    Ok(())
}

pub async fn sync_with_peer(
    store: &Store,
    config: &AppConfig,
    peer_base_url: &str,
    token: &str,
) -> Result<SyncSummary, String> {
    let base = peer_base_url.trim_end_matches('/');
    let client = Client::builder()
        .no_proxy()
        .build()
        .unwrap_or_else(|_| Client::new());
    let mut summary = SyncSummary::default();

    // 1. Pull pending items from peer
    let pending_url = format!("{base}/api/v1/sync/pending");
    let pending_resp = client
        .get(&pending_url)
        .header("X-MiniDrop-Token", token)
        .send()
        .await
        .map_err(|e| format!("Failed to fetch peer pending items: {e}"))?;

    if !pending_resp.status().is_success() {
        return Err(format!(
            "Peer pending endpoint returned HTTP {}",
            pending_resp.status()
        ));
    }

    let pending_items: Vec<SyncItemDto> = pending_resp
        .json()
        .await
        .map_err(|e| format!("Failed to parse peer pending JSON: {e}"))?;

    let mut ack_ids = Vec::new();
    for dto in pending_items {
        if store.has_id(&dto.id).await {
            ack_ids.push(dto.id);
            continue;
        }

        let now = Utc::now().to_rfc3339();
        match dto.kind {
            ItemKind::Text => {
                let item = TransferItem {
                    id: dto.id.clone(),
                    sender_id: dto.sender_id,
                    sender_name: dto.sender_name,
                    kind: ItemKind::Text,
                    text_content: dto.text_content,
                    file_name: None,
                    file_size: None,
                    sha256: None,
                    mime_type: dto.mime_type,
                    local_path: None,
                    direction: Direction::Incoming,
                    status: SyncStatus::Synced,
                    created_at: dto.created_at,
                    synced_at: Some(now),
                };
                store
                    .add_item(item)
                    .await
                    .map_err(|e| format!("Failed to save pulled text: {e}"))?;
                ack_ids.push(dto.id);
                summary.pulled += 1;
            }
            ItemKind::File => {
                let (final_path, actual_size, actual_sha) =
                    resumable_download_file(&client, store, base, token, &dto).await?;
                let file_name = dto
                    .file_name
                    .clone()
                    .unwrap_or_else(|| format!("{}.bin", dto.id));
                let item = TransferItem {
                    id: dto.id.clone(),
                    sender_id: dto.sender_id,
                    sender_name: dto.sender_name,
                    kind: ItemKind::File,
                    text_content: None,
                    file_name: Some(file_name),
                    file_size: Some(actual_size),
                    sha256: Some(actual_sha),
                    mime_type: dto.mime_type,
                    local_path: Some(final_path.to_string_lossy().to_string()),
                    direction: Direction::Incoming,
                    status: SyncStatus::Synced,
                    created_at: dto.created_at,
                    synced_at: Some(now),
                };
                store
                    .add_item(item)
                    .await
                    .map_err(|e| format!("Failed to save pulled file record: {e}"))?;
                ack_ids.push(dto.id);
                summary.pulled += 1;
            }
        }
    }

    if !ack_ids.is_empty() {
        let ack_url = format!("{base}/api/v1/sync/ack");
        let ack_resp = client
            .post(&ack_url)
            .header("X-MiniDrop-Token", token)
            .json(&AckRequest {
                ids: ack_ids,
                receiver_id: config.device_id.clone(),
            })
            .send()
            .await
            .map_err(|e| format!("Failed to send ACK: {e}"))?;
        if !ack_resp.status().is_success() {
            return Err(format!("Peer ACK returned HTTP {}", ack_resp.status()));
        }
    }

    // 2. Push local pending outgoing items to peer
    let outgoing = store.pending_outgoing_items().await;
    let mut pushed_ids = Vec::new();
    for item in outgoing {
        match item.kind {
            ItemKind::Text => {
                let text = match item.text_content {
                    Some(t) if !t.trim().is_empty() => t,
                    _ => continue,
                };
                let push_url = format!("{base}/api/v1/sync/push/text");
                let resp = client
                    .post(&push_url)
                    .header("X-MiniDrop-Token", token)
                    .json(&PushTextRequest {
                        id: Some(item.id.clone()),
                        sender_id: item.sender_id.clone(),
                        sender_name: item.sender_name.clone(),
                        text,
                        created_at: Some(item.created_at.clone()),
                    })
                    .send()
                    .await
                    .map_err(|e| format!("Failed to push text: {e}"))?;

                if !resp.status().is_success() {
                    return Err(format!("Push text returned HTTP {}", resp.status()));
                }
                let parsed: PushResponse = resp
                    .json()
                    .await
                    .map_err(|e| format!("Invalid push text response: {e}"))?;
                if parsed.ok {
                    pushed_ids.push(item.id);
                    summary.pushed += 1;
                }
            }
            ItemKind::File => {
                let local_path = match item.local_path {
                    Some(ref p) => p.clone(),
                    None => continue,
                };
                resumable_upload_file(&client, base, token, &item, Path::new(&local_path)).await?;
                pushed_ids.push(item.id);
                summary.pushed += 1;
            }
        }
    }

    if !pushed_ids.is_empty() {
        store
            .mark_synced(&pushed_ids)
            .await
            .map_err(|e| format!("Failed to mark local items synced: {e}"))?;
    }

    Ok(summary)
}
