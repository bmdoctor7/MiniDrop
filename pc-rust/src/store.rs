use crate::config::replace_file;
use crate::model::{Direction, ItemKind, SseEvent, SyncItemDto, SyncStatus, TransferItem};
use chrono::Utc;
use futures_util::Stream;
use sha2::{Digest, Sha256};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use tokio::fs::File;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::sync::{broadcast, RwLock};
use uuid::Uuid;

#[derive(Clone)]
pub struct Store {
    data_dir: PathBuf,
    received_dir: Arc<std::sync::RwLock<PathBuf>>,
    outbox_dir: PathBuf,
    items: Arc<RwLock<Vec<TransferItem>>>,
    events: broadcast::Sender<SseEvent>,
}

pub struct SavedFileInfo {
    pub path: PathBuf,
    pub size: u64,
    pub sha256: String,
}

impl Store {
    pub fn load(data_dir: &Path, received_dir: &Path, outbox_dir: &Path) -> std::io::Result<Self> {
        std::fs::create_dir_all(data_dir)?;
        std::fs::create_dir_all(received_dir)?;
        std::fs::create_dir_all(outbox_dir)?;
        std::fs::create_dir_all(data_dir.join("uploads"))?;

        let state_path = data_dir.join("state.json");
        let items = if state_path.exists() {
            let content = std::fs::read_to_string(&state_path)?;
            serde_json::from_str::<Vec<TransferItem>>(&content).unwrap_or_default()
        } else {
            Vec::new()
        };

        let (events, _) = broadcast::channel(128);
        Ok(Self {
            data_dir: data_dir.to_path_buf(),
            received_dir: Arc::new(std::sync::RwLock::new(received_dir.to_path_buf())),
            outbox_dir: outbox_dir.to_path_buf(),
            items: Arc::new(RwLock::new(items)),
            events,
        })
    }

    pub fn received_dir(&self) -> PathBuf {
        self.received_dir
            .read()
            .map(|g| g.clone())
            .unwrap_or_else(|e| e.into_inner().clone())
    }

    pub fn received_dir_handle(&self) -> Arc<std::sync::RwLock<PathBuf>> {
        Arc::clone(&self.received_dir)
    }

    pub fn set_received_dir(&self, new_dir: PathBuf) -> std::io::Result<()> {
        std::fs::create_dir_all(&new_dir)?;
        if let Ok(mut guard) = self.received_dir.write() {
            *guard = new_dir;
        }
        self.emit("config_updated", None);
        Ok(())
    }

    pub fn outbox_dir(&self) -> &Path {
        &self.outbox_dir
    }

    pub fn uploads_dir(&self) -> PathBuf {
        let dir = self.data_dir.join("uploads");
        let _ = std::fs::create_dir_all(&dir);
        dir
    }

    pub fn subscribe(&self) -> broadcast::Receiver<SseEvent> {
        self.events.subscribe()
    }

    pub fn notify_peer_change(&self) {
        self.emit("peer_updated", None);
    }

    fn emit(&self, kind: &str, item_id: Option<String>) {
        let _ = self.events.send(SseEvent {
            kind: kind.to_string(),
            item_id,
        });
    }

    fn persist_snapshot(&self, snapshot: &[TransferItem]) -> std::io::Result<()> {
        let state_path = self.data_dir.join("state.json");
        let tmp_path = self.data_dir.join("state.json.tmp");
        let json = serde_json::to_string_pretty(snapshot)?;
        std::fs::write(&tmp_path, json)?;
        replace_file(&tmp_path, &state_path)
    }

    pub async fn list_dtos(&self) -> Vec<SyncItemDto> {
        let guard = self.items.read().await;
        guard.iter().map(SyncItemDto::from).collect()
    }

    pub async fn pending_outgoing_dtos(&self) -> Vec<SyncItemDto> {
        let guard = self.items.read().await;
        guard
            .iter()
            .filter(|it| it.direction == Direction::Outgoing && it.status == SyncStatus::Pending)
            .map(SyncItemDto::from)
            .collect()
    }

    pub async fn pending_outgoing_items(&self) -> Vec<TransferItem> {
        let guard = self.items.read().await;
        guard
            .iter()
            .filter(|it| it.direction == Direction::Outgoing && it.status == SyncStatus::Pending)
            .cloned()
            .collect()
    }

    pub async fn get_by_id(&self, id: &str) -> Option<TransferItem> {
        let guard = self.items.read().await;
        guard.iter().find(|it| it.id == id).cloned()
    }

    pub async fn has_id(&self, id: &str) -> bool {
        let guard = self.items.read().await;
        guard.iter().any(|it| it.id == id)
    }

    pub async fn add_item(&self, item: TransferItem) -> std::io::Result<(TransferItem, bool)> {
        let mut guard = self.items.write().await;
        if let Some(existing) = guard.iter().find(|it| it.id == item.id) {
            return Ok((existing.clone(), false));
        }
        guard.push(item.clone());
        self.persist_snapshot(&guard)?;
        drop(guard);
        self.emit("item_added", Some(item.id.clone()));
        Ok((item, true))
    }

    pub async fn mark_synced(&self, ids: &[String]) -> std::io::Result<usize> {
        if ids.is_empty() {
            return Ok(0);
        }
        let now = Utc::now().to_rfc3339();
        let mut guard = self.items.write().await;
        let mut count = 0usize;
        for item in guard.iter_mut() {
            if item.direction == Direction::Outgoing
                && item.status == SyncStatus::Pending
                && ids.iter().any(|id| id == &item.id)
            {
                item.status = SyncStatus::Synced;
                item.synced_at = Some(now.clone());
                count += 1;
            }
        }
        if count > 0 {
            self.persist_snapshot(&guard)?;
            drop(guard);
            self.emit("items_synced", None);
        }
        Ok(count)
    }

    pub async fn delete_item(&self, id: &str) -> std::io::Result<bool> {
        let mut guard = self.items.write().await;
        let pos = match guard.iter().position(|it| it.id == id) {
            Some(p) => p,
            None => return Ok(false),
        };
        let removed = guard.remove(pos);
        self.persist_snapshot(&guard)?;
        drop(guard);

        if removed.direction == Direction::Outgoing {
            if let Some(path) = removed.local_path {
                let _ = tokio::fs::remove_file(path).await;
            }
        }
        self.emit("item_deleted", Some(id.to_string()));
        Ok(true)
    }

    pub async fn clear_history(&self) -> std::io::Result<usize> {
        let mut guard = self.items.write().await;
        let drained: Vec<TransferItem> = guard.drain(..).collect();
        let count = drained.len();
        self.persist_snapshot(&guard)?;
        drop(guard);

        for item in drained {
            if item.direction == Direction::Outgoing {
                if let Some(path) = item.local_path {
                    let _ = tokio::fs::remove_file(path).await;
                }
            }
        }
        self.emit("history_cleared", None);
        Ok(count)
    }

    pub async fn queue_local_text(
        &self,
        sender_id: &str,
        sender_name: &str,
        text: String,
    ) -> std::io::Result<TransferItem> {
        let item = TransferItem {
            id: Uuid::new_v4().to_string(),
            sender_id: sender_id.to_string(),
            sender_name: sender_name.to_string(),
            kind: ItemKind::Text,
            text_content: Some(text),
            file_name: None,
            file_size: None,
            sha256: None,
            mime_type: Some("text/plain".to_string()),
            local_path: None,
            direction: Direction::Outgoing,
            status: SyncStatus::Pending,
            created_at: Utc::now().to_rfc3339(),
            synced_at: None,
        };
        let (saved, _) = self.add_item(item).await?;
        Ok(saved)
    }

    pub async fn queue_local_file_bytes(
        &self,
        sender_id: &str,
        sender_name: &str,
        raw_file_name: &str,
        mime_type: Option<String>,
        bytes: &[u8],
    ) -> std::io::Result<TransferItem> {
        let safe_name = sanitize_filename(raw_file_name);
        let id = Uuid::new_v4().to_string();
        let dest = self.outbox_dir.join(format!("{id}_{safe_name}"));
        tokio::fs::write(&dest, bytes).await?;

        let mut hasher = Sha256::new();
        hasher.update(bytes);
        let sha256 = hex::encode(hasher.finalize());

        let item = TransferItem {
            id,
            sender_id: sender_id.to_string(),
            sender_name: sender_name.to_string(),
            kind: ItemKind::File,
            text_content: None,
            file_name: Some(safe_name),
            file_size: Some(bytes.len() as u64),
            sha256: Some(sha256),
            mime_type,
            local_path: Some(dest.to_string_lossy().to_string()),
            direction: Direction::Outgoing,
            status: SyncStatus::Pending,
            created_at: Utc::now().to_rfc3339(),
            synced_at: None,
        };
        let (saved, _) = self.add_item(item).await?;
        Ok(saved)
    }

    pub async fn queue_local_file_from_path(
        &self,
        sender_id: &str,
        sender_name: &str,
        src_path: &Path,
    ) -> Result<TransferItem, String> {
        let raw_file_name = src_path
            .file_name()
            .and_then(|s| s.to_str())
            .ok_or_else(|| format!("Invalid file path: {}", src_path.display()))?;
        let safe_name = sanitize_filename(raw_file_name);
        let id = Uuid::new_v4().to_string();
        let dest = self.outbox_dir.join(format!("{id}_{safe_name}"));
        let tmp_dest = self.outbox_dir.join(format!(".part_{id}_{safe_name}"));

        let mut src = File::open(src_path)
            .await
            .map_err(|e| format!("Failed to open {}: {e}", src_path.display()))?;
        let mut dst = File::create(&tmp_dest)
            .await
            .map_err(|e| format!("Failed to create outbox file: {e}"))?;

        let mut hasher = Sha256::new();
        let mut total_size: u64 = 0;
        let mut buf = vec![0u8; 64 * 1024];

        loop {
            let n = match src.read(&mut buf).await {
                Ok(n) => n,
                Err(e) => {
                    let _ = tokio::fs::remove_file(&tmp_dest).await;
                    return Err(format!("Failed to read {}: {e}", src_path.display()));
                }
            };
            if n == 0 {
                break;
            }
            if let Err(e) = dst.write_all(&buf[..n]).await {
                let _ = tokio::fs::remove_file(&tmp_dest).await;
                return Err(format!("Failed to write outbox file: {e}"));
            }
            hasher.update(&buf[..n]);
            total_size += n as u64;
        }

        if let Err(e) = dst.flush().await {
            let _ = tokio::fs::remove_file(&tmp_dest).await;
            return Err(format!("Failed to flush outbox file: {e}"));
        }
        drop(dst);

        if let Err(e) = tokio::fs::rename(&tmp_dest, &dest).await {
            let _ = tokio::fs::remove_file(&tmp_dest).await;
            return Err(format!("Failed to finalize outbox file: {e}"));
        }

        let sha256 = hex::encode(hasher.finalize());
        let item = TransferItem {
            id,
            sender_id: sender_id.to_string(),
            sender_name: sender_name.to_string(),
            kind: ItemKind::File,
            text_content: None,
            file_name: Some(safe_name),
            file_size: Some(total_size),
            sha256: Some(sha256),
            mime_type: None,
            local_path: Some(dest.to_string_lossy().to_string()),
            direction: Direction::Outgoing,
            status: SyncStatus::Pending,
            created_at: Utc::now().to_rfc3339(),
            synced_at: None,
        };
        let (saved, _) = self
            .add_item(item)
            .await
            .map_err(|e| format!("Failed to persist outbox item: {e}"))?;
        Ok(saved)
    }
}

pub fn sanitize_filename(name: &str) -> String {
    let base = name
        .rsplit(['/', '\\'])
        .next()
        .unwrap_or("file.bin")
        .trim();
    let cleaned: String = base
        .chars()
        .map(|c| match c {
            '<' | '>' | ':' | '"' | '/' | '\\' | '|' | '?' | '*' => '_',
            c if c.is_control() => '_',
            other => other,
        })
        .collect();
    let trimmed = cleaned.trim_matches('.').trim();
    if trimmed.is_empty() {
        "file.bin".to_string()
    } else {
        trimmed.to_string()
    }
}

pub fn unique_file_path(dir: &Path, safe_name: &str) -> PathBuf {
    let candidate = dir.join(safe_name);
    if !candidate.exists() {
        return candidate;
    }

    let path_obj = Path::new(safe_name);
    let stem = path_obj
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or(safe_name);
    let ext = path_obj.extension().and_then(|e| e.to_str());

    for idx in 1..10_000 {
        let next_name = match ext {
            Some(e) if !e.is_empty() => format!("{stem} ({idx}).{e}"),
            _ => format!("{stem} ({idx})"),
        };
        let next_path = dir.join(next_name);
        if !next_path.exists() {
            return next_path;
        }
    }
    dir.join(format!("{}_{}", Uuid::new_v4(), safe_name))
}

pub async fn stream_to_file_with_sha256<S, E>(
    dest_dir: &Path,
    raw_file_name: &str,
    expected_sha256: Option<&str>,
    mut stream: S,
) -> Result<SavedFileInfo, String>
where
    S: Stream<Item = Result<bytes::Bytes, E>> + Unpin,
    E: std::fmt::Display,
{
    let safe_name = sanitize_filename(raw_file_name);
    let final_path = unique_file_path(dest_dir, &safe_name);
    let tmp_path = dest_dir.join(format!(".part_{}_{}", Uuid::new_v4(), safe_name));

    let mut file = File::create(&tmp_path)
        .await
        .map_err(|e| format!("Failed to create temp file: {e}"))?;
    let mut hasher = Sha256::new();
    let mut total_size: u64 = 0;

    while let Some(chunk_res) = futures_util::StreamExt::next(&mut stream).await {
        let chunk = match chunk_res {
            Ok(c) => c,
            Err(e) => {
                let _ = tokio::fs::remove_file(&tmp_path).await;
                return Err(format!("Stream read error: {e}"));
            }
        };
        if let Err(e) = file.write_all(&chunk).await {
            let _ = tokio::fs::remove_file(&tmp_path).await;
            return Err(format!("File write error: {e}"));
        }
        hasher.update(&chunk);
        total_size += chunk.len() as u64;
    }

    if let Err(e) = file.flush().await {
        let _ = tokio::fs::remove_file(&tmp_path).await;
        return Err(format!("File flush error: {e}"));
    }
    drop(file);

    let actual_sha = hex::encode(hasher.finalize());
    if let Some(expected) = expected_sha256 {
        let expected_norm = expected.trim().to_lowercase();
        if !expected_norm.is_empty() && expected_norm != actual_sha {
            let _ = tokio::fs::remove_file(&tmp_path).await;
            return Err(format!(
                "SHA-256 mismatch: expected {expected_norm}, got {actual_sha}"
            ));
        }
    }

    if let Err(e) = tokio::fs::rename(&tmp_path, &final_path).await {
        let _ = tokio::fs::remove_file(&tmp_path).await;
        return Err(format!("Failed to finalize received file: {e}"));
    }

    Ok(SavedFileInfo {
        path: final_path,
        size: total_size,
        sha256: actual_sha,
    })
}

pub async fn compute_file_sha256(path: &Path) -> std::io::Result<String> {
    let mut file = File::open(path).await?;
    let mut hasher = Sha256::new();
    let mut buf = vec![0u8; 64 * 1024];
    loop {
        let n = file.read(&mut buf).await?;
        if n == 0 {
            break;
        }
        hasher.update(&buf[..n]);
    }
    Ok(hex::encode(hasher.finalize()))
}

pub async fn move_file_cross_device(src: &Path, dst: &Path) -> std::io::Result<()> {
    if tokio::fs::rename(src, dst).await.is_ok() {
        return Ok(());
    }
    tokio::fs::copy(src, dst).await?;
    let _ = tokio::fs::remove_file(src).await;
    Ok(())
}
