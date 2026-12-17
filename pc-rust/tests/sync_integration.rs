use minidrop::config::{AppConfig, CliOptions};
use minidrop::discovery::PeerRegistry;
use minidrop::model::{Direction, ItemKind, SyncStatus};
use minidrop::server::{build_router, AppState};
use minidrop::store::Store;
use minidrop::sync_engine::sync_with_peer;
use std::fs;
use std::net::SocketAddr;
use std::path::PathBuf;
use std::sync::Arc;
use tokio::net::TcpListener;
use uuid::Uuid;

struct TempDirGuard(PathBuf);

impl TempDirGuard {
    fn new(prefix: &str) -> Self {
        let dir = std::env::temp_dir().join(format!("minidrop_test_{prefix}_{}", Uuid::new_v4()));
        fs::create_dir_all(&dir).expect("create temp test dir");
        Self(dir)
    }

    fn path(&self) -> &PathBuf {
        &self.0
    }
}

impl Drop for TempDirGuard {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn setup_node(dir: &PathBuf, name: &str, pin: &str) -> (AppConfig, Store) {
    let opts = CliOptions {
        port: Some(0),
        discovery_port: Some(0),
        data_dir: Some(dir.clone()),
        pin: Some(pin.to_string()),
        headless: true,
        no_browser: true,
        ..Default::default()
    };
    let mut cfg = AppConfig::load_or_create(dir, &opts).expect("load config");
    cfg.device_name = name.to_string();
    let store = Store::load(&cfg.data_dir, &cfg.received_dir, &cfg.outbox_dir).expect("load store");
    (cfg, store)
}

#[tokio::test]
async fn offline_outbox_persists_across_restart() {
    let tmp = TempDirGuard::new("persist");
    let (cfg, store) = setup_node(tmp.path(), "PC-Test", "123456");

    let text_item = store
        .queue_local_text(&cfg.device_id, &cfg.device_name, "Offline hello".to_string())
        .await
        .expect("queue text");
    let file_bytes = b"binary payload for offline queue 0123456789";
    let file_item = store
        .queue_local_file_bytes(
            &cfg.device_id,
            &cfg.device_name,
            "report.bin",
            Some("application/octet-stream".to_string()),
            file_bytes,
        )
        .await
        .expect("queue file");

    drop(store);

    let reloaded = Store::load(&cfg.data_dir, &cfg.received_dir, &cfg.outbox_dir).expect("reload");
    let pending = reloaded.pending_outgoing_dtos().await;
    assert_eq!(pending.len(), 2);

    let p_text = pending.iter().find(|i| i.id == text_item.id).unwrap();
    assert_eq!(p_text.kind, ItemKind::Text);
    assert_eq!(p_text.text_content.as_deref(), Some("Offline hello"));
    assert_eq!(p_text.status, SyncStatus::Pending);

    let p_file = pending.iter().find(|i| i.id == file_item.id).unwrap();
    assert_eq!(p_file.kind, ItemKind::File);
    assert_eq!(p_file.file_name.as_deref(), Some("report.bin"));
    assert_eq!(p_file.sha256, file_item.sha256);
    assert_eq!(p_file.status, SyncStatus::Pending);
}

#[tokio::test]
async fn bidirectional_offline_to_online_sync() {
    let tmp_a = TempDirGuard::new("node_a");
    let tmp_b = TempDirGuard::new("node_b");
    let (cfg_a, store_a) = setup_node(tmp_a.path(), "Windows-PC", "654321");
    let (cfg_b, store_b) = setup_node(tmp_b.path(), "Android-Phone", "654321");

    // Both devices queue items while disconnected
    let pc_bytes: Vec<u8> = (0..16384u32).map(|i| (i % 251) as u8).collect();
    let pc_text = store_a
        .queue_local_text(&cfg_a.device_id, &cfg_a.device_name, "PC -> Phone".to_string())
        .await
        .expect("pc text");
    let pc_file = store_a
        .queue_local_file_bytes(
            &cfg_a.device_id,
            &cfg_a.device_name,
            "pc_bundle.bin",
            None,
            &pc_bytes,
        )
        .await
        .expect("pc file");

    let phone_bytes: Vec<u8> = (0..8192u32).map(|i| ((i * 7) % 253) as u8).collect();
    let phone_text = store_b
        .queue_local_text(&cfg_b.device_id, &cfg_b.device_name, "Phone -> PC".to_string())
        .await
        .expect("phone text");
    let phone_file = store_b
        .queue_local_file_bytes(
            &cfg_b.device_id,
            &cfg_b.device_name,
            "photo_clip.jpg",
            Some("image/jpeg".to_string()),
            &phone_bytes,
        )
        .await
        .expect("phone file");

    // Start Node A server on ephemeral localhost port
    let state_a = Arc::new(AppState {
        config: cfg_a.clone(),
        store: store_a.clone(),
        peers: PeerRegistry::new(),
    });
    let listener = TcpListener::bind("127.0.0.1:0").await.expect("bind");
    let port = listener.local_addr().unwrap().port();
    let app = build_router(state_a).into_make_service_with_connect_info::<SocketAddr>();
    let server_handle = tokio::spawn(async move {
        let _ = axum::serve(listener, app).await;
    });

    let base_url_a = format!("http://127.0.0.1:{port}");

    // Node B comes online and syncs with Node A
    let summary = sync_with_peer(&store_b, &cfg_b, &base_url_a, &cfg_a.pair_pin)
        .await
        .expect("first sync");
    assert_eq!(summary.pulled, 2);
    assert_eq!(summary.pushed, 2);

    // Verify Node A outgoing items became Synced, and Node A received Node B's items
    assert!(store_a.pending_outgoing_dtos().await.is_empty());
    let a_items = store_a.list_dtos().await;
    assert_eq!(a_items.len(), 4);
    assert!(a_items
        .iter()
        .any(|i| i.id == phone_text.id && i.direction == Direction::Incoming));
    let a_recv_file = store_a.get_by_id(&phone_file.id).await.unwrap();
    assert_eq!(a_recv_file.direction, Direction::Incoming);
    assert_eq!(a_recv_file.sha256, phone_file.sha256);
    let a_saved_bytes = fs::read(a_recv_file.local_path.unwrap()).unwrap();
    assert_eq!(a_saved_bytes, phone_bytes);

    // Verify Node B outgoing items became Synced, and Node B received Node A's items
    assert!(store_b.pending_outgoing_dtos().await.is_empty());
    let b_items = store_b.list_dtos().await;
    assert_eq!(b_items.len(), 4);
    assert!(b_items
        .iter()
        .any(|i| i.id == pc_text.id && i.direction == Direction::Incoming));
    let b_recv_file = store_b.get_by_id(&pc_file.id).await.unwrap();
    assert_eq!(b_recv_file.direction, Direction::Incoming);
    assert_eq!(b_recv_file.sha256, pc_file.sha256);
    let b_saved_bytes = fs::read(b_recv_file.local_path.unwrap()).unwrap();
    assert_eq!(b_saved_bytes, pc_bytes);

    // Second sync must be idempotent (0 pulled, 0 pushed, still 4 items each)
    let summary_2 = sync_with_peer(&store_b, &cfg_b, &base_url_a, &cfg_a.pair_pin)
        .await
        .expect("second sync");
    assert_eq!(summary_2.pulled, 0);
    assert_eq!(summary_2.pushed, 0);
    assert_eq!(store_a.list_dtos().await.len(), 4);
    assert_eq!(store_b.list_dtos().await.len(), 4);

    server_handle.abort();
}

#[tokio::test]
async fn auth_token_enforced_for_sync_api() {
    let tmp = TempDirGuard::new("auth");
    let (cfg, store) = setup_node(tmp.path(), "PC-Auth", "998877");
    let state = Arc::new(AppState {
        config: cfg,
        store,
        peers: PeerRegistry::new(),
    });

    let listener = TcpListener::bind("127.0.0.1:0").await.expect("bind");
    let port = listener.local_addr().unwrap().port();
    let app = build_router(state).into_make_service_with_connect_info::<SocketAddr>();
    let server_handle = tokio::spawn(async move {
        let _ = axum::serve(listener, app).await;
    });

    let client = reqwest::Client::new();
    let url = format!("http://127.0.0.1:{port}/api/v1/sync/pending");

    let no_tok = client.get(&url).send().await.unwrap();
    assert_eq!(no_tok.status(), reqwest::StatusCode::UNAUTHORIZED);

    let wrong_tok = client
        .get(&url)
        .header("X-MiniDrop-Token", "000000")
        .send()
        .await
        .unwrap();
    assert_eq!(wrong_tok.status(), reqwest::StatusCode::UNAUTHORIZED);

    let ok_tok = client
        .get(&url)
        .header("X-MiniDrop-Token", "998877")
        .send()
        .await
        .unwrap();
    assert_eq!(ok_tok.status(), reqwest::StatusCode::OK);

    server_handle.abort();
}

#[tokio::test]
async fn local_send_path_enqueues_file_with_sha256() {
    let tmp = TempDirGuard::new("local_path");
    let (cfg, store) = setup_node(tmp.path(), "PC-LocalPath", "112233");

    let src_file = tmp.path().join("sample_asset.bin");
    let payload: Vec<u8> = (0..4096u32).map(|i| ((i * 13) % 251) as u8).collect();
    fs::write(&src_file, &payload).expect("write sample file");

    let state = Arc::new(AppState {
        config: cfg,
        store: store.clone(),
        peers: PeerRegistry::new(),
    });

    let listener = TcpListener::bind("127.0.0.1:0").await.expect("bind");
    let port = listener.local_addr().unwrap().port();
    let app = build_router(state).into_make_service_with_connect_info::<SocketAddr>();
    let server_handle = tokio::spawn(async move {
        let _ = axum::serve(listener, app).await;
    });

    let client = reqwest::Client::new();
    let resp = client
        .post(format!("http://127.0.0.1:{port}/api/v1/local/send/path"))
        .json(&minidrop::model::LocalSendPathsRequest {
            paths: vec![src_file.to_string_lossy().to_string()],
        })
        .send()
        .await
        .expect("post send path");
    assert_eq!(resp.status(), reqwest::StatusCode::OK);

    let pending = store.pending_outgoing_dtos().await;
    assert_eq!(pending.len(), 1);
    assert_eq!(pending[0].file_name.as_deref(), Some("sample_asset.bin"));
    assert_eq!(pending[0].file_size, Some(4096));
    assert_eq!(pending[0].status, SyncStatus::Pending);
    assert!(pending[0].sha256.as_ref().map(|s| s.len() == 64).unwrap_or(false));

    server_handle.abort();
}

#[tokio::test]
async fn local_set_received_dir_updates_config_and_save_target() {
    let tmp = TempDirGuard::new("recv_dir");
    let custom_dir = tmp.path().join("MyPhoneFiles");
    let (cfg, store) = setup_node(tmp.path(), "PC-RecvDir", "445566");

    let state = Arc::new(AppState {
        config: cfg.clone(),
        store: store.clone(),
        peers: PeerRegistry::new(),
    });

    let listener = TcpListener::bind("127.0.0.1:0").await.expect("bind");
    let port = listener.local_addr().unwrap().port();
    let app = build_router(state).into_make_service_with_connect_info::<SocketAddr>();
    let server_handle = tokio::spawn(async move {
        let _ = axum::serve(listener, app).await;
    });

    let client = reqwest::Client::new();
    let set_resp = client
        .post(format!("http://127.0.0.1:{port}/api/v1/local/set-received-dir"))
        .json(&minidrop::model::LocalSetReceivedDirRequest {
            path: custom_dir.to_string_lossy().to_string(),
        })
        .send()
        .await
        .expect("set received dir");
    assert_eq!(set_resp.status(), reqwest::StatusCode::OK);

    // Info endpoint reports new directory
    let info: minidrop::model::DeviceInfoDto = client
        .get(format!("http://127.0.0.1:{port}/api/v1/info"))
        .send()
        .await
        .unwrap()
        .json()
        .await
        .unwrap();
    assert_eq!(
        info.received_dir.as_deref(),
        Some(custom_dir.to_string_lossy().as_ref())
    );

    // Config on disk was updated
    let cfg_disk = fs::read_to_string(tmp.path().join("config.json")).unwrap();
    let parsed: AppConfig = serde_json::from_str(&cfg_disk).unwrap();
    assert_eq!(parsed.received_dir, custom_dir);

    // Push a file from peer and verify it lands inside custom_dir
    let meta = serde_json::to_string(&minidrop::model::PushFileMeta {
        id: None,
        sender_id: "phone-1".to_string(),
        sender_name: "Phone".to_string(),
        file_name: "custom_target.txt".to_string(),
        file_size: Some(11),
        sha256: None,
        mime_type: Some("text/plain".to_string()),
        created_at: None,
    })
    .unwrap();
    let form = reqwest::multipart::Form::new()
        .text("meta", meta)
        .part(
            "file",
            reqwest::multipart::Part::bytes(b"hello world".to_vec())
                .file_name("custom_target.txt"),
        );
    let push_resp = client
        .post(format!("http://127.0.0.1:{port}/api/v1/sync/push/file"))
        .header("X-MiniDrop-Token", "445566")
        .multipart(form)
        .send()
        .await
        .unwrap();
    assert_eq!(push_resp.status(), reqwest::StatusCode::OK);
    assert!(custom_dir.join("custom_target.txt").exists());
    assert_eq!(
        fs::read(custom_dir.join("custom_target.txt")).unwrap(),
        b"hello world"
    );

    server_handle.abort();
}

#[tokio::test]
async fn clear_history_removes_items_and_keeps_received_files() {
    let tmp = TempDirGuard::new("clear_history");
    let (cfg, store) = setup_node(tmp.path(), "PC-Clear", "778899");

    // Queue an outgoing text and receive an incoming file
    store
        .queue_local_text(&cfg.device_id, &cfg.device_name, "temp note".to_string())
        .await
        .unwrap();

    let state = Arc::new(AppState {
        config: cfg.clone(),
        store: store.clone(),
        peers: PeerRegistry::new(),
    });
    let listener = TcpListener::bind("127.0.0.1:0").await.expect("bind");
    let port = listener.local_addr().unwrap().port();
    let app = build_router(state).into_make_service_with_connect_info::<SocketAddr>();
    let server_handle = tokio::spawn(async move {
        let _ = axum::serve(listener, app).await;
    });

    let client = reqwest::Client::new();
    let meta = serde_json::to_string(&minidrop::model::PushFileMeta {
        id: None,
        sender_id: "phone-1".to_string(),
        sender_name: "Phone".to_string(),
        file_name: "keep_me.txt".to_string(),
        file_size: Some(9),
        sha256: None,
        mime_type: Some("text/plain".to_string()),
        created_at: None,
    })
    .unwrap();
    let form = reqwest::multipart::Form::new()
        .text("meta", meta)
        .part(
            "file",
            reqwest::multipart::Part::bytes(b"kept file".to_vec()).file_name("keep_me.txt"),
        );
    let push_resp = client
        .post(format!("http://127.0.0.1:{port}/api/v1/sync/push/file"))
        .header("X-MiniDrop-Token", "778899")
        .multipart(form)
        .send()
        .await
        .unwrap();
    assert_eq!(push_resp.status(), reqwest::StatusCode::OK);
    assert_eq!(store.list_dtos().await.len(), 2);

    // Clear all history
    let del_resp = client
        .delete(format!("http://127.0.0.1:{port}/api/v1/items"))
        .header("X-MiniDrop-Token", "778899")
        .send()
        .await
        .unwrap();
    assert_eq!(del_resp.status(), reqwest::StatusCode::OK);
    assert!(store.list_dtos().await.is_empty());

    // Received file on disk must NOT be deleted
    assert!(cfg.received_dir.join("keep_me.txt").exists());

    server_handle.abort();
}

#[tokio::test]
async fn resumable_download_range_206_and_integrity() {
    let tmp = TempDirGuard::new("range_dl");
    let (cfg, store) = setup_node(tmp.path(), "PC-Range", "114477");

    let payload: Vec<u8> = (0..10_000u32).map(|i| ((i * 19) % 251) as u8).collect();
    let file_item = store
        .queue_local_file_bytes(
            &cfg.device_id,
            &cfg.device_name,
            "large_video.bin",
            None,
            &payload,
        )
        .await
        .unwrap();

    let state = Arc::new(AppState {
        config: cfg,
        store,
        peers: PeerRegistry::new(),
    });
    let listener = TcpListener::bind("127.0.0.1:0").await.expect("bind");
    let port = listener.local_addr().unwrap().port();
    let app = build_router(state).into_make_service_with_connect_info::<SocketAddr>();
    let server_handle = tokio::spawn(async move {
        let _ = axum::serve(listener, app).await;
    });

    let client = reqwest::Client::new();
    let url = format!("http://127.0.0.1:{port}/api/v1/files/{}", file_item.id);

    // 1. Fetch first 3000 bytes
    let part1 = client
        .get(&url)
        .header("X-MiniDrop-Token", "114477")
        .header("Range", "bytes=0-2999")
        .send()
        .await
        .unwrap();
    assert_eq!(part1.status(), reqwest::StatusCode::PARTIAL_CONTENT);
    assert_eq!(
        part1.headers().get("content-range").unwrap().to_str().unwrap(),
        "bytes 0-2999/10000"
    );
    let b1 = part1.bytes().await.unwrap();
    assert_eq!(b1.len(), 3000);

    // 2. Resume from byte 3000 to EOF
    let part2 = client
        .get(&url)
        .header("X-MiniDrop-Token", "114477")
        .header("Range", "bytes=3000-")
        .send()
        .await
        .unwrap();
    assert_eq!(part2.status(), reqwest::StatusCode::PARTIAL_CONTENT);
    assert_eq!(
        part2.headers().get("content-range").unwrap().to_str().unwrap(),
        "bytes 3000-9999/10000"
    );
    let b2 = part2.bytes().await.unwrap();
    assert_eq!(b2.len(), 7000);

    let mut combined = Vec::with_capacity(10_000);
    combined.extend_from_slice(&b1);
    combined.extend_from_slice(&b2);
    assert_eq!(combined, payload);

    // 3. Out-of-bounds range returns 416
    let oob = client
        .get(&url)
        .header("X-MiniDrop-Token", "114477")
        .header("Range", "bytes=10000-")
        .send()
        .await
        .unwrap();
    assert_eq!(oob.status(), reqwest::StatusCode::RANGE_NOT_SATISFIABLE);

    server_handle.abort();
}

#[tokio::test]
async fn resumable_chunked_upload_recovers_after_interruption() {
    let tmp = TempDirGuard::new("chunk_ul");
    let (cfg, store) = setup_node(tmp.path(), "PC-Upload", "225588");

    let payload: Vec<u8> = (0..12_345u32).map(|i| ((i * 29) % 241) as u8).collect();
    let expected_sha = {
        use sha2::{Digest, Sha256};
        let mut h = Sha256::new();
        h.update(&payload);
        hex::encode(h.finalize())
    };
    let upload_id = Uuid::new_v4().to_string();

    let state = Arc::new(AppState {
        config: cfg.clone(),
        store: store.clone(),
        peers: PeerRegistry::new(),
    });
    let listener = TcpListener::bind("127.0.0.1:0").await.expect("bind");
    let port = listener.local_addr().unwrap().port();
    let app = build_router(state).into_make_service_with_connect_info::<SocketAddr>();
    let server_handle = tokio::spawn(async move {
        let _ = axum::serve(listener, app).await;
    });

    let client = reqwest::Client::new();
    let base = format!("http://127.0.0.1:{port}");

    // 1. Init session and upload first 5000 bytes
    let init1: minidrop::model::UploadInitResponse = client
        .post(format!("{base}/api/v1/sync/upload/init"))
        .header("X-MiniDrop-Token", "225588")
        .json(&minidrop::model::UploadInitRequest {
            id: upload_id.clone(),
            sender_id: "phone-1".to_string(),
            sender_name: "Phone".to_string(),
            file_name: "resumed_archive.zip".to_string(),
            file_size: payload.len() as u64,
            sha256: Some(expected_sha.clone()),
            mime_type: Some("application/zip".to_string()),
            created_at: None,
        })
        .send()
        .await
        .unwrap()
        .json()
        .await
        .unwrap();
    assert!(!init1.already_completed);
    assert_eq!(init1.offset, 0);

    let chunk1 = client
        .put(format!("{base}/api/v1/sync/upload/{upload_id}?offset=0"))
        .header("X-MiniDrop-Token", "225588")
        .body(payload[..5000].to_vec())
        .send()
        .await
        .unwrap();
    assert_eq!(chunk1.status(), reqwest::StatusCode::OK);

    // 2. Simulate disconnect & reconnect: re-init must tell us to resume at offset 5000
    let init2: minidrop::model::UploadInitResponse = client
        .post(format!("{base}/api/v1/sync/upload/init"))
        .header("X-MiniDrop-Token", "225588")
        .json(&minidrop::model::UploadInitRequest {
            id: upload_id.clone(),
            sender_id: "phone-1".to_string(),
            sender_name: "Phone".to_string(),
            file_name: "resumed_archive.zip".to_string(),
            file_size: payload.len() as u64,
            sha256: Some(expected_sha.clone()),
            mime_type: Some("application/zip".to_string()),
            created_at: None,
        })
        .send()
        .await
        .unwrap()
        .json()
        .await
        .unwrap();
    assert!(!init2.already_completed);
    assert_eq!(init2.offset, 5000);

    // Mismatched offset returns 409 Conflict
    let bad_offset = client
        .put(format!("{base}/api/v1/sync/upload/{upload_id}?offset=0"))
        .header("X-MiniDrop-Token", "225588")
        .body(payload[..100].to_vec())
        .send()
        .await
        .unwrap();
    assert_eq!(bad_offset.status(), reqwest::StatusCode::CONFLICT);

    // 3. Upload remaining bytes from offset 5000 and complete
    let chunk2 = client
        .put(format!("{base}/api/v1/sync/upload/{upload_id}?offset=5000"))
        .header("X-MiniDrop-Token", "225588")
        .body(payload[5000..].to_vec())
        .send()
        .await
        .unwrap();
    assert_eq!(chunk2.status(), reqwest::StatusCode::OK);

    let comp = client
        .post(format!("{base}/api/v1/sync/upload/{upload_id}/complete"))
        .header("X-MiniDrop-Token", "225588")
        .send()
        .await
        .unwrap();
    assert_eq!(comp.status(), reqwest::StatusCode::OK);

    let saved = store.get_by_id(&upload_id).await.unwrap();
    assert_eq!(saved.file_size, Some(payload.len() as u64));
    assert_eq!(saved.sha256.as_deref(), Some(expected_sha.as_str()));
    assert_eq!(fs::read(saved.local_path.unwrap()).unwrap(), payload);

    server_handle.abort();
}

#[cfg(target_os = "windows")]
#[test]
fn autostart_registry_unicode_roundtrip() {
    let subkey = format!(r"Software\MiniDropTest_{}", Uuid::new_v4());
    let val = r#""D:\MySource\DeskBox\文档\MiniDrop\minidrop.exe" --minimized"#;

    minidrop::autostart::set_reg_sz_at(&subkey, "MiniDrop", val).expect("write reg");
    let read_back = minidrop::autostart::get_reg_sz_at(&subkey, "MiniDrop");
    assert_eq!(read_back.as_deref(), Some(val));

    minidrop::autostart::delete_reg_value_at(&subkey, "MiniDrop").expect("delete value");
    assert_eq!(minidrop::autostart::get_reg_sz_at(&subkey, "MiniDrop"), None);
    let _ = minidrop::autostart::delete_reg_key_at(&subkey);
}
