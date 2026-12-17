use crate::config::AppConfig;
use crate::discovery::{broadcast_probe_once, list_lan_ipv4s, PeerRegistry};
use crate::model::{
    AckRequest, AckResponse, DeviceInfoDto, Direction, ItemKind, LocalSendPathsRequest,
    LocalSendTextRequest, LocalSetAutostartRequest, LocalSetReceivedDirRequest, PushFileMeta,
    PushResponse, PushTextRequest, SyncItemDto, SyncStatus, TransferItem, UploadChunkResponse,
    UploadInitRequest, UploadInitResponse,
};
use crate::store::{
    compute_file_sha256, move_file_cross_device, sanitize_filename, stream_to_file_with_sha256,
    unique_file_path, Store,
};
use axum::body::Body;
use axum::extract::{ConnectInfo, DefaultBodyLimit, Extension, Multipart, Path, Query, State};
use axum::http::{header, HeaderMap, StatusCode};
use axum::response::sse::{Event, KeepAlive, Sse};
use axum::response::{Html, IntoResponse, Response};
use axum::routing::{delete, get, post, put};
use axum::{Json, Router};
use chrono::Utc;
use futures_util::{Stream, StreamExt};
use qrcode::render::svg;
use qrcode::QrCode;
use serde::Deserialize;
use std::convert::Infallible;
use std::io::SeekFrom;
use std::net::SocketAddr;
use std::sync::Arc;
use std::time::Duration;
use tokio::fs::{File, OpenOptions};
use tokio::io::{AsyncReadExt, AsyncSeekExt, AsyncWriteExt};
use tokio::sync::broadcast;
use tokio_util::io::ReaderStream;
use tower_http::cors::{Any, CorsLayer};
use uuid::Uuid;

const WEB_UI_HTML: &str = include_str!("web_ui.html");
const APP_ICON_PNG: &[u8] = include_bytes!("../assets/app_icon_64.png");

#[derive(Clone)]
pub struct AppState {
    pub config: AppConfig,
    pub store: Store,
    pub peers: PeerRegistry,
}

#[derive(Debug, Deserialize)]
pub struct TokenQuery {
    pub token: Option<String>,
}

#[derive(Debug, Deserialize)]
pub struct QrQuery {
    pub ip: Option<String>,
    pub token: Option<String>,
}

#[derive(Debug, Deserialize)]
pub struct OpenFileQuery {
    pub action: Option<String>,
}

#[derive(Debug, Deserialize)]
pub struct UploadChunkQuery {
    pub offset: u64,
    pub token: Option<String>,
}

fn is_loopback(conn: &Option<Extension<ConnectInfo<SocketAddr>>>) -> bool {
    match conn {
        Some(Extension(ConnectInfo(addr))) => addr.ip().is_loopback(),
        None => false,
    }
}

async fn record_remote_activity(
    state: &AppState,
    conn: &Option<Extension<ConnectInfo<SocketAddr>>>,
    name: Option<String>,
) {
    if let Some(Extension(ConnectInfo(addr))) = conn {
        if !addr.ip().is_loopback() {
            let changed = state
                .peers
                .touch_http_peer(addr.ip().to_string(), name)
                .await;
            if changed {
                state.store.notify_peer_change();
            }
        }
    }
}

struct RemoteSseGuard {
    state: Arc<AppState>,
    active: bool,
    remote_ip: Option<String>,
}

impl Drop for RemoteSseGuard {
    fn drop(&mut self) {
        if self.active {
            self.state.peers.dec_remote_sse();
            if let Some(ip) = self.remote_ip.take() {
                let state = Arc::clone(&self.state);
                tokio::spawn(async move {
                    state.peers.remove_http_peer(&ip).await;
                    state.store.notify_peer_change();
                });
            } else {
                self.state.store.notify_peer_change();
            }
        }
    }
}

fn extract_token(headers: &HeaderMap, token_param: Option<&str>) -> Option<String> {
    for header_name in ["X-MiniDrop-Token", "X-LanDrop-Token"] {
        if let Some(val) = headers.get(header_name).and_then(|v| v.to_str().ok()) {
            let t = val.trim();
            if !t.is_empty() {
                return Some(t.to_string());
            }
        }
    }
    if let Some(t) = token_param {
        let trimmed = t.trim();
        if !trimmed.is_empty() {
            return Some(trimmed.to_string());
        }
    }
    None
}

fn authorize_ui_or_token(
    state: &AppState,
    headers: &HeaderMap,
    token_param: Option<&str>,
    conn: &Option<Extension<ConnectInfo<SocketAddr>>>,
) -> Result<(), StatusCode> {
    if is_loopback(conn) {
        return Ok(());
    }
    if let Some(tok) = extract_token(headers, token_param) {
        if tok == state.config.pair_pin {
            return Ok(());
        }
    }
    Err(StatusCode::UNAUTHORIZED)
}

fn authorize_token_strict(
    state: &AppState,
    headers: &HeaderMap,
    token_param: Option<&str>,
) -> Result<(), StatusCode> {
    if let Some(tok) = extract_token(headers, token_param) {
        if tok == state.config.pair_pin {
            return Ok(());
        }
    }
    Err(StatusCode::UNAUTHORIZED)
}

pub fn build_router(state: Arc<AppState>) -> Router {
    let cors = CorsLayer::new()
        .allow_origin(Any)
        .allow_methods(Any)
        .allow_headers(Any);

    Router::new()
        .route("/", get(serve_web_ui))
        .route("/icon.png", get(serve_icon_png))
        .route("/api/v1/info", get(get_info))
        .route("/api/v1/qr.svg", get(get_qr_svg))
        .route("/api/v1/items", get(list_items).delete(clear_items))
        .route("/api/v1/items/:id", delete(delete_item))
        .route("/api/v1/events", get(sse_events))
        .route("/api/v1/local/send/text", post(local_send_text))
        .route("/api/v1/local/send/file", post(local_send_file))
        .route("/api/v1/local/send/path", post(local_send_path))
        .route("/api/v1/local/open-folder", post(local_open_folder))
        .route("/api/v1/local/set-received-dir", post(local_set_received_dir))
        .route("/api/v1/local/set-autostart", post(local_set_autostart))
        .route("/api/v1/local/refresh-connection", post(local_refresh_connection))
        .route("/api/v1/local/open-file/:id", post(local_open_file))
        .route("/api/v1/files/:id", get(download_file))
        .route("/api/v1/sync/pending", get(sync_pending))
        .route("/api/v1/sync/ack", post(sync_ack))
        .route("/api/v1/sync/push/text", post(sync_push_text))
        .route("/api/v1/sync/push/file", post(sync_push_file))
        .route("/api/v1/sync/upload/init", post(upload_init))
        .route("/api/v1/sync/upload/:id", put(upload_chunk))
        .route("/api/v1/sync/upload/:id/complete", post(upload_complete))
        .layer(DefaultBodyLimit::disable())
        .layer(cors)
        .with_state(state)
}

async fn serve_web_ui() -> Html<&'static str> {
    Html(WEB_UI_HTML)
}

async fn serve_icon_png() -> Response {
    (
        [
            (header::CONTENT_TYPE, "image/png"),
            (header::CACHE_CONTROL, "public, max-age=86400"),
        ],
        APP_ICON_PNG,
    )
        .into_response()
}

async fn get_info(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Query(query): Query<TokenQuery>,
    conn: Option<Extension<ConnectInfo<SocketAddr>>>,
) -> Json<DeviceInfoDto> {
    let local = is_loopback(&conn);
    let authed = local
        || extract_token(&headers, query.token.as_deref())
            .map(|t| t == state.config.pair_pin)
            .unwrap_or(false);

    let lan_ips = list_lan_ipv4s();
    if authed && !local {
        record_remote_activity(&state, &conn, None).await;
    }
    let peers = if authed {
        state.peers.list_active().await
    } else {
        Vec::new()
    };
    let phone_connected = if authed {
        state.peers.is_phone_connected().await
    } else {
        false
    };

    Json(DeviceInfoDto {
        device_id: state.config.device_id.clone(),
        device_name: state.config.device_name.clone(),
        platform: std::env::consts::OS.to_string(),
        http_port: state.config.http_port,
        discovery_port: state.config.discovery_port,
        lan_ips,
        pair_pin: if local {
            Some(state.config.pair_pin.clone())
        } else {
            None
        },
        received_dir: if local {
            Some(state.store.received_dir().to_string_lossy().to_string())
        } else {
            None
        },
        peers,
        phone_connected,
        auto_start: if local {
            crate::autostart::is_autostart_enabled()
        } else {
            false
        },
    })
}

async fn get_qr_svg(
    State(state): State<Arc<AppState>>,
    Query(qr): Query<QrQuery>,
    headers: HeaderMap,
    conn: Option<Extension<ConnectInfo<SocketAddr>>>,
) -> Result<Response, StatusCode> {
    authorize_ui_or_token(&state, &headers, qr.token.as_deref(), &conn)?;

    let lan_ips = list_lan_ipv4s();
    let chosen_ip = qr
        .ip
        .filter(|s| !s.trim().is_empty())
        .or_else(|| lan_ips.into_iter().next())
        .unwrap_or_else(|| "127.0.0.1".to_string());

    let url = format!(
        "http://{}:{}/?token={}",
        chosen_ip, state.config.http_port, state.config.pair_pin
    );

    let code = QrCode::new(url.as_bytes()).map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;
    let svg_xml = code
        .render::<svg::Color>()
        .min_dimensions(220, 220)
        .dark_color(svg::Color("#0f172a"))
        .light_color(svg::Color("#ffffff"))
        .build();

    Ok((
        StatusCode::OK,
        [(header::CONTENT_TYPE, "image/svg+xml; charset=utf-8")],
        svg_xml,
    )
        .into_response())
}

async fn list_items(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Query(query): Query<TokenQuery>,
    conn: Option<Extension<ConnectInfo<SocketAddr>>>,
) -> Result<Json<Vec<SyncItemDto>>, StatusCode> {
    authorize_ui_or_token(&state, &headers, query.token.as_deref(), &conn)?;
    record_remote_activity(&state, &conn, None).await;
    Ok(Json(state.store.list_dtos().await))
}

async fn delete_item(
    State(state): State<Arc<AppState>>,
    Path(id): Path<String>,
    headers: HeaderMap,
    Query(query): Query<TokenQuery>,
    conn: Option<Extension<ConnectInfo<SocketAddr>>>,
) -> Result<StatusCode, StatusCode> {
    authorize_ui_or_token(&state, &headers, query.token.as_deref(), &conn)?;
    match state.store.delete_item(&id).await {
        Ok(true) => Ok(StatusCode::NO_CONTENT),
        Ok(false) => Err(StatusCode::NOT_FOUND),
        Err(_) => Err(StatusCode::INTERNAL_SERVER_ERROR),
    }
}

async fn clear_items(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Query(query): Query<TokenQuery>,
    conn: Option<Extension<ConnectInfo<SocketAddr>>>,
) -> Result<Json<serde_json::Value>, StatusCode> {
    authorize_ui_or_token(&state, &headers, query.token.as_deref(), &conn)?;
    let cleared = state
        .store
        .clear_history()
        .await
        .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;
    Ok(Json(serde_json::json!({
        "ok": true,
        "cleared": cleared
    })))
}

async fn sse_events(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Query(query): Query<TokenQuery>,
    conn: Option<Extension<ConnectInfo<SocketAddr>>>,
) -> Result<Sse<impl Stream<Item = Result<Event, Infallible>>>, StatusCode> {
    authorize_ui_or_token(&state, &headers, query.token.as_deref(), &conn)?;
    let remote = !is_loopback(&conn);
    let remote_ip = if remote {
        conn.as_ref().map(|Extension(ConnectInfo(addr))| addr.ip().to_string())
    } else {
        None
    };
    if remote {
        state.peers.inc_remote_sse();
        record_remote_activity(&state, &conn, None).await;
        state.store.notify_peer_change();
    }
    let guard = RemoteSseGuard {
        state: Arc::clone(&state),
        active: remote,
        remote_ip,
    };
    let rx = state.store.subscribe();

    let stream = futures_util::stream::unfold((rx, guard), |(mut rx, guard)| async move {
        loop {
            match rx.recv().await {
                Ok(ev) => {
                    let json = serde_json::to_string(&ev).unwrap_or_else(|_| "{}".to_string());
                    let event = Event::default().event("update").data(json);
                    return Some((Ok(event), (rx, guard)));
                }
                Err(broadcast::error::RecvError::Lagged(_)) => continue,
                Err(broadcast::error::RecvError::Closed) => return None,
            }
        }
    });

    Ok(Sse::new(stream).keep_alive(KeepAlive::new().interval(Duration::from_secs(5))))
}

async fn local_send_text(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Query(query): Query<TokenQuery>,
    conn: Option<Extension<ConnectInfo<SocketAddr>>>,
    Json(req): Json<LocalSendTextRequest>,
) -> Result<Json<SyncItemDto>, StatusCode> {
    authorize_ui_or_token(&state, &headers, query.token.as_deref(), &conn)?;
    if req.text.trim().is_empty() {
        return Err(StatusCode::BAD_REQUEST);
    }
    let item = state
        .store
        .queue_local_text(&state.config.device_id, &state.config.device_name, req.text)
        .await
        .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;
    Ok(Json(SyncItemDto::from(&item)))
}

async fn local_send_file(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Query(query): Query<TokenQuery>,
    conn: Option<Extension<ConnectInfo<SocketAddr>>>,
    mut multipart: Multipart,
) -> Result<Json<Vec<SyncItemDto>>, StatusCode> {
    authorize_ui_or_token(&state, &headers, query.token.as_deref(), &conn)?;
    let mut created = Vec::new();

    while let Some(field) = multipart
        .next_field()
        .await
        .map_err(|_| StatusCode::BAD_REQUEST)?
    {
        let raw_name = field
            .file_name()
            .map(|s| s.to_string())
            .unwrap_or_else(|| "upload.bin".to_string());
        let mime_type = field.content_type().map(|m| m.to_string());
        let safe_name = sanitize_filename(&raw_name);
        let id = Uuid::new_v4().to_string();

        let saved = stream_to_file_with_sha256(
            state.store.outbox_dir(),
            &format!("{id}_{safe_name}"),
            None,
            field,
        )
        .await
        .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;

        let item = TransferItem {
            id,
            sender_id: state.config.device_id.clone(),
            sender_name: state.config.device_name.clone(),
            kind: ItemKind::File,
            text_content: None,
            file_name: Some(safe_name),
            file_size: Some(saved.size),
            sha256: Some(saved.sha256),
            mime_type,
            local_path: Some(saved.path.to_string_lossy().to_string()),
            direction: Direction::Outgoing,
            status: SyncStatus::Pending,
            created_at: Utc::now().to_rfc3339(),
            synced_at: None,
        };

        let (stored, _) = state
            .store
            .add_item(item)
            .await
            .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;
        created.push(SyncItemDto::from(&stored));
    }

    if created.is_empty() {
        return Err(StatusCode::BAD_REQUEST);
    }
    Ok(Json(created))
}

async fn local_open_folder(
    State(state): State<Arc<AppState>>,
    conn: Option<Extension<ConnectInfo<SocketAddr>>>,
) -> Result<StatusCode, StatusCode> {
    if !is_loopback(&conn) {
        return Err(StatusCode::FORBIDDEN);
    }
    #[cfg(target_os = "windows")]
    {
        let dir = state.store.received_dir();
        let _ = std::process::Command::new("explorer.exe").arg(dir).spawn();
    }
    Ok(StatusCode::NO_CONTENT)
}

async fn local_set_received_dir(
    State(state): State<Arc<AppState>>,
    conn: Option<Extension<ConnectInfo<SocketAddr>>>,
    Json(req): Json<LocalSetReceivedDirRequest>,
) -> Result<Json<serde_json::Value>, StatusCode> {
    if !is_loopback(&conn) {
        return Err(StatusCode::FORBIDDEN);
    }
    let trimmed = req.path.trim();
    if trimmed.is_empty() {
        return Err(StatusCode::BAD_REQUEST);
    }
    let new_path = std::path::PathBuf::from(trimmed);
    state
        .store
        .set_received_dir(new_path.clone())
        .map_err(|_| StatusCode::BAD_REQUEST)?;

    let mut cfg = state.config.clone();
    cfg.received_dir = new_path.clone();
    cfg.save().map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;

    Ok(Json(serde_json::json!({
        "ok": true,
        "received_dir": new_path.to_string_lossy().to_string()
    })))
}

async fn local_set_autostart(
    State(state): State<Arc<AppState>>,
    conn: Option<Extension<ConnectInfo<SocketAddr>>>,
    Json(req): Json<LocalSetAutostartRequest>,
) -> Result<Json<serde_json::Value>, StatusCode> {
    if !is_loopback(&conn) {
        return Err(StatusCode::FORBIDDEN);
    }
    crate::autostart::set_autostart_enabled(req.enabled).map_err(|e| {
        eprintln!("[autostart] {e}");
        StatusCode::INTERNAL_SERVER_ERROR
    })?;
    state.store.notify_peer_change();
    Ok(Json(serde_json::json!({
        "ok": true,
        "auto_start": crate::autostart::is_autostart_enabled()
    })))
}

async fn local_refresh_connection(
    State(state): State<Arc<AppState>>,
    conn: Option<Extension<ConnectInfo<SocketAddr>>>,
) -> Result<Json<DeviceInfoDto>, StatusCode> {
    if !is_loopback(&conn) {
        return Err(StatusCode::FORBIDDEN);
    }
    state.peers.clear_http_peers().await;
    broadcast_probe_once(&state.config).await;
    tokio::time::sleep(Duration::from_millis(350)).await;
    state.store.notify_peer_change();

    let lan_ips = list_lan_ipv4s();
    let peers = state.peers.list_active().await;
    let phone_connected = state.peers.is_phone_connected().await;

    Ok(Json(DeviceInfoDto {
        device_id: state.config.device_id.clone(),
        device_name: state.config.device_name.clone(),
        platform: std::env::consts::OS.to_string(),
        http_port: state.config.http_port,
        discovery_port: state.config.discovery_port,
        lan_ips,
        pair_pin: Some(state.config.pair_pin.clone()),
        received_dir: Some(state.store.received_dir().to_string_lossy().to_string()),
        peers,
        phone_connected,
        auto_start: crate::autostart::is_autostart_enabled(),
    }))
}

async fn local_send_path(
    State(state): State<Arc<AppState>>,
    conn: Option<Extension<ConnectInfo<SocketAddr>>>,
    Json(req): Json<LocalSendPathsRequest>,
) -> Result<Json<Vec<SyncItemDto>>, StatusCode> {
    if !is_loopback(&conn) {
        return Err(StatusCode::FORBIDDEN);
    }
    let mut created = Vec::new();
    for raw_path in req.paths {
        let p = std::path::PathBuf::from(raw_path.trim());
        if !p.is_file() {
            continue;
        }
        let item = state
            .store
            .queue_local_file_from_path(&state.config.device_id, &state.config.device_name, &p)
            .await
            .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;
        created.push(SyncItemDto::from(&item));
    }
    if created.is_empty() {
        return Err(StatusCode::BAD_REQUEST);
    }
    Ok(Json(created))
}

async fn local_open_file(
    State(state): State<Arc<AppState>>,
    Path(id): Path<String>,
    Query(query): Query<OpenFileQuery>,
    conn: Option<Extension<ConnectInfo<SocketAddr>>>,
) -> Result<StatusCode, StatusCode> {
    if !is_loopback(&conn) {
        return Err(StatusCode::FORBIDDEN);
    }
    let item = state
        .store
        .get_by_id(&id)
        .await
        .ok_or(StatusCode::NOT_FOUND)?;
    let local_path = item.local_path.ok_or(StatusCode::NOT_FOUND)?;
    if !std::path::Path::new(&local_path).exists() {
        return Err(StatusCode::NOT_FOUND);
    }
    #[cfg(target_os = "windows")]
    {
        if query.action.as_deref() == Some("open") {
            let _ = std::process::Command::new("cmd")
                .args(["/C", "start", "", &local_path])
                .spawn();
        } else {
            let _ = std::process::Command::new("explorer.exe")
                .arg(format!("/select,{local_path}"))
                .spawn();
        }
    }
    #[cfg(not(target_os = "windows"))]
    let _ = query;

    Ok(StatusCode::NO_CONTENT)
}

fn parse_byte_range(header_val: &str, total_len: u64) -> Option<Result<(u64, u64), ()>> {
    let spec = header_val.trim().strip_prefix("bytes=")?;
    let first = spec.split(',').next()?.trim();
    let (start_s, end_s) = first.split_once('-')?;
    let start_s = start_s.trim();
    let end_s = end_s.trim();

    if start_s.is_empty() {
        let suffix: u64 = end_s.parse().ok()?;
        if suffix == 0 || total_len == 0 {
            return Some(Err(()));
        }
        let start = total_len.saturating_sub(suffix);
        return Some(Ok((start, total_len - 1)));
    }

    let start: u64 = start_s.parse().ok()?;
    if start >= total_len {
        return Some(Err(()));
    }
    let end = if end_s.is_empty() {
        total_len - 1
    } else {
        let parsed_end: u64 = end_s.parse().ok()?;
        if parsed_end < start {
            return Some(Err(()));
        }
        parsed_end.min(total_len - 1)
    };
    Some(Ok((start, end)))
}

async fn download_file(
    State(state): State<Arc<AppState>>,
    Path(id): Path<String>,
    headers: HeaderMap,
    Query(query): Query<TokenQuery>,
    conn: Option<Extension<ConnectInfo<SocketAddr>>>,
) -> Result<Response, StatusCode> {
    authorize_ui_or_token(&state, &headers, query.token.as_deref(), &conn)?;

    let item = state
        .store
        .get_by_id(&id)
        .await
        .ok_or(StatusCode::NOT_FOUND)?;
    let path = item.local_path.ok_or(StatusCode::NOT_FOUND)?;
    let mut file = File::open(&path).await.map_err(|_| StatusCode::NOT_FOUND)?;
    let total_len = file
        .metadata()
        .await
        .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?
        .len();

    let file_name = item
        .file_name
        .unwrap_or_else(|| "download.bin".to_string())
        .replace('"', "_");
    let content_type = item
        .mime_type
        .unwrap_or_else(|| "application/octet-stream".to_string());
    let disposition = format!("attachment; filename=\"{file_name}\"");

    if let Some(range_str) = headers.get(header::RANGE).and_then(|v| v.to_str().ok()) {
        if let Some(range_res) = parse_byte_range(range_str, total_len) {
            match range_res {
                Ok((start, end)) => {
                    let len = end - start + 1;
                    file.seek(SeekFrom::Start(start))
                        .await
                        .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;
                    let stream = ReaderStream::new(file.take(len));
                    let body = Body::from_stream(stream);
                    return Response::builder()
                        .status(StatusCode::PARTIAL_CONTENT)
                        .header(header::CONTENT_TYPE, content_type)
                        .header(header::CONTENT_DISPOSITION, disposition)
                        .header(header::ACCEPT_RANGES, "bytes")
                        .header(
                            header::CONTENT_RANGE,
                            format!("bytes {start}-{end}/{total_len}"),
                        )
                        .header(header::CONTENT_LENGTH, len.to_string())
                        .body(body)
                        .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR);
                }
                Err(()) => {
                    return Response::builder()
                        .status(StatusCode::RANGE_NOT_SATISFIABLE)
                        .header(header::CONTENT_RANGE, format!("bytes */{total_len}"))
                        .body(Body::empty())
                        .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR);
                }
            }
        }
    }

    let stream = ReaderStream::new(file);
    let body = Body::from_stream(stream);

    Response::builder()
        .status(StatusCode::OK)
        .header(header::CONTENT_TYPE, content_type)
        .header(header::CONTENT_DISPOSITION, disposition)
        .header(header::ACCEPT_RANGES, "bytes")
        .header(header::CONTENT_LENGTH, total_len.to_string())
        .body(body)
        .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)
}

async fn sync_pending(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Query(query): Query<TokenQuery>,
    conn: Option<Extension<ConnectInfo<SocketAddr>>>,
) -> Result<Json<Vec<SyncItemDto>>, StatusCode> {
    authorize_token_strict(&state, &headers, query.token.as_deref())?;
    record_remote_activity(&state, &conn, None).await;
    Ok(Json(state.store.pending_outgoing_dtos().await))
}

async fn sync_ack(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Query(query): Query<TokenQuery>,
    conn: Option<Extension<ConnectInfo<SocketAddr>>>,
    Json(req): Json<AckRequest>,
) -> Result<Json<AckResponse>, StatusCode> {
    authorize_token_strict(&state, &headers, query.token.as_deref())?;
    record_remote_activity(&state, &conn, None).await;
    let _ = &req.receiver_id;
    let acked_count = state
        .store
        .mark_synced(&req.ids)
        .await
        .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;
    Ok(Json(AckResponse {
        ok: true,
        acked_count,
    }))
}

async fn sync_push_text(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Query(query): Query<TokenQuery>,
    conn: Option<Extension<ConnectInfo<SocketAddr>>>,
    Json(req): Json<PushTextRequest>,
) -> Result<Json<PushResponse>, StatusCode> {
    authorize_token_strict(&state, &headers, query.token.as_deref())?;
    if req.text.trim().is_empty() {
        return Err(StatusCode::BAD_REQUEST);
    }
    record_remote_activity(&state, &conn, Some(req.sender_name.clone())).await;

    let id = req.id.unwrap_or_else(|| Uuid::new_v4().to_string());
    let now = Utc::now().to_rfc3339();
    let item = TransferItem {
        id: id.clone(),
        sender_id: req.sender_id,
        sender_name: req.sender_name,
        kind: ItemKind::Text,
        text_content: Some(req.text),
        file_name: None,
        file_size: None,
        sha256: None,
        mime_type: Some("text/plain".to_string()),
        local_path: None,
        direction: Direction::Incoming,
        status: SyncStatus::Synced,
        created_at: req.created_at.unwrap_or_else(|| now.clone()),
        synced_at: Some(now),
    };

    let (stored, _) = state
        .store
        .add_item(item)
        .await
        .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;

    Ok(Json(PushResponse {
        ok: true,
        ack_id: stored.id.clone(),
        item: SyncItemDto::from(&stored),
    }))
}

async fn sync_push_file(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Query(query): Query<TokenQuery>,
    conn: Option<Extension<ConnectInfo<SocketAddr>>>,
    mut multipart: Multipart,
) -> Result<Json<PushResponse>, StatusCode> {
    authorize_token_strict(&state, &headers, query.token.as_deref())?;

    let mut meta: Option<PushFileMeta> = None;
    let mut stored_response: Option<PushResponse> = None;

    while let Some(field) = multipart
        .next_field()
        .await
        .map_err(|_| StatusCode::BAD_REQUEST)?
    {
        let field_name = field.name().unwrap_or("").to_string();
        if field_name == "meta" {
            let text = field.text().await.map_err(|_| StatusCode::BAD_REQUEST)?;
            meta = Some(serde_json::from_str(&text).map_err(|_| StatusCode::BAD_REQUEST)?);
            continue;
        }

        if field_name == "file" {
            let field_file_name = field.file_name().map(|s| s.to_string());
            let field_mime = field.content_type().map(|s| s.to_string());
            let parsed_meta = meta.take().unwrap_or_else(|| PushFileMeta {
                id: None,
                sender_id: "remote-device".to_string(),
                sender_name: "Phone".to_string(),
                file_name: field_file_name
                    .clone()
                    .unwrap_or_else(|| "file.bin".to_string()),
                file_size: None,
                sha256: None,
                mime_type: field_mime.clone(),
                created_at: None,
            });

            let item_id = parsed_meta
                .id
                .clone()
                .unwrap_or_else(|| Uuid::new_v4().to_string());
            record_remote_activity(&state, &conn, Some(parsed_meta.sender_name.clone())).await;

            if let Some(existing) = state.store.get_by_id(&item_id).await {
                stored_response = Some(PushResponse {
                    ok: true,
                    ack_id: existing.id.clone(),
                    item: SyncItemDto::from(&existing),
                });
                break;
            }

            let raw_name = if !parsed_meta.file_name.trim().is_empty() {
                parsed_meta.file_name.clone()
            } else {
                field_file_name.unwrap_or_else(|| "file.bin".to_string())
            };
            let safe_name = sanitize_filename(&raw_name);

            let saved = stream_to_file_with_sha256(
                &state.store.received_dir(),
                &safe_name,
                parsed_meta.sha256.as_deref(),
                field,
            )
            .await
            .map_err(|e| {
                eprintln!("[sync_push_file] {e}");
                StatusCode::BAD_REQUEST
            })?;

            let now = Utc::now().to_rfc3339();
            let item = TransferItem {
                id: item_id.clone(),
                sender_id: parsed_meta.sender_id,
                sender_name: parsed_meta.sender_name,
                kind: ItemKind::File,
                text_content: None,
                file_name: Some(safe_name),
                file_size: Some(saved.size),
                sha256: Some(saved.sha256),
                mime_type: parsed_meta.mime_type.or(field_mime),
                local_path: Some(saved.path.to_string_lossy().to_string()),
                direction: Direction::Incoming,
                status: SyncStatus::Synced,
                created_at: parsed_meta.created_at.unwrap_or_else(|| now.clone()),
                synced_at: Some(now),
            };

            let (stored, _) = state
                .store
                .add_item(item)
                .await
                .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;

            stored_response = Some(PushResponse {
                ok: true,
                ack_id: stored.id.clone(),
                item: SyncItemDto::from(&stored),
            });
            break;
        }
    }

    stored_response.map(Json).ok_or(StatusCode::BAD_REQUEST)
}

const UPLOAD_CHUNK_SIZE: u64 = 2 * 1024 * 1024;

fn sanitize_upload_id(raw: &str) -> Result<String, StatusCode> {
    let cleaned: String = raw
        .trim()
        .chars()
        .filter(|c| c.is_ascii_alphanumeric() || *c == '-' || *c == '_')
        .collect();
    if cleaned.is_empty() || cleaned.len() > 128 {
        Err(StatusCode::BAD_REQUEST)
    } else {
        Ok(cleaned)
    }
}

async fn upload_init(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Query(query): Query<TokenQuery>,
    conn: Option<Extension<ConnectInfo<SocketAddr>>>,
    Json(req): Json<UploadInitRequest>,
) -> Result<Json<UploadInitResponse>, StatusCode> {
    authorize_token_strict(&state, &headers, query.token.as_deref())?;
    record_remote_activity(&state, &conn, Some(req.sender_name.clone())).await;

    let safe_id = sanitize_upload_id(&req.id)?;
    if let Some(existing) = state.store.get_by_id(&safe_id).await {
        return Ok(Json(UploadInitResponse {
            already_completed: true,
            offset: req.file_size,
            chunk_size: UPLOAD_CHUNK_SIZE,
            item: Some(SyncItemDto::from(&existing)),
        }));
    }

    let uploads_dir = state.store.uploads_dir();
    let meta_path = uploads_dir.join(format!("{safe_id}.meta.json"));
    let part_path = uploads_dir.join(format!("{safe_id}.part"));

    let mut clean_req = req.clone();
    clean_req.id = safe_id.clone();
    let meta_json =
        serde_json::to_string_pretty(&clean_req).map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;
    tokio::fs::write(&meta_path, meta_json)
        .await
        .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;

    let offset = match tokio::fs::metadata(&part_path).await {
        Ok(m) if m.len() <= req.file_size => m.len(),
        _ => {
            let _ = File::create(&part_path)
                .await
                .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;
            0
        }
    };

    Ok(Json(UploadInitResponse {
        already_completed: false,
        offset,
        chunk_size: UPLOAD_CHUNK_SIZE,
        item: None,
    }))
}

async fn upload_chunk(
    State(state): State<Arc<AppState>>,
    Path(id): Path<String>,
    headers: HeaderMap,
    Query(query): Query<UploadChunkQuery>,
    conn: Option<Extension<ConnectInfo<SocketAddr>>>,
    body: Body,
) -> Result<Response, StatusCode> {
    authorize_token_strict(&state, &headers, query.token.as_deref())?;
    record_remote_activity(&state, &conn, None).await;

    let safe_id = sanitize_upload_id(&id)?;
    let part_path = state.store.uploads_dir().join(format!("{safe_id}.part"));
    let cur_len = tokio::fs::metadata(&part_path)
        .await
        .map_err(|_| StatusCode::NOT_FOUND)?
        .len();

    if cur_len != query.offset {
        let body = serde_json::json!({
            "ok": false,
            "expected_offset": cur_len
        });
        return Ok((StatusCode::CONFLICT, Json(body)).into_response());
    }

    let mut file = OpenOptions::new()
        .write(true)
        .append(true)
        .open(&part_path)
        .await
        .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;

    let mut stream = body.into_data_stream();
    let mut written: u64 = 0;
    while let Some(chunk_res) = stream.next().await {
        let chunk = chunk_res.map_err(|_| StatusCode::BAD_REQUEST)?;
        file.write_all(&chunk)
            .await
            .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;
        written += chunk.len() as u64;
    }
    file.flush()
        .await
        .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;

    Ok(Json(UploadChunkResponse {
        ok: true,
        offset: cur_len + written,
    })
    .into_response())
}

async fn upload_complete(
    State(state): State<Arc<AppState>>,
    Path(id): Path<String>,
    headers: HeaderMap,
    Query(query): Query<TokenQuery>,
    conn: Option<Extension<ConnectInfo<SocketAddr>>>,
) -> Result<Json<PushResponse>, StatusCode> {
    authorize_token_strict(&state, &headers, query.token.as_deref())?;
    record_remote_activity(&state, &conn, None).await;

    let safe_id = sanitize_upload_id(&id)?;
    let uploads_dir = state.store.uploads_dir();
    let meta_path = uploads_dir.join(format!("{safe_id}.meta.json"));
    let part_path = uploads_dir.join(format!("{safe_id}.part"));

    if let Some(existing) = state.store.get_by_id(&safe_id).await {
        let _ = tokio::fs::remove_file(&part_path).await;
        let _ = tokio::fs::remove_file(&meta_path).await;
        return Ok(Json(PushResponse {
            ok: true,
            ack_id: existing.id.clone(),
            item: SyncItemDto::from(&existing),
        }));
    }

    let meta_bytes = tokio::fs::read(&meta_path)
        .await
        .map_err(|_| StatusCode::NOT_FOUND)?;
    let meta: UploadInitRequest =
        serde_json::from_slice(&meta_bytes).map_err(|_| StatusCode::BAD_REQUEST)?;

    let actual_size = tokio::fs::metadata(&part_path)
        .await
        .map_err(|_| StatusCode::NOT_FOUND)?
        .len();
    if actual_size != meta.file_size {
        return Err(StatusCode::BAD_REQUEST);
    }

    let actual_sha = compute_file_sha256(&part_path)
        .await
        .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;
    if let Some(ref expected) = meta.sha256 {
        let exp_norm = expected.trim().to_lowercase();
        if !exp_norm.is_empty() && exp_norm != actual_sha {
            let _ = tokio::fs::remove_file(&part_path).await;
            let _ = tokio::fs::remove_file(&meta_path).await;
            return Err(StatusCode::BAD_REQUEST);
        }
    }

    let safe_name = sanitize_filename(&meta.file_name);
    let final_path = unique_file_path(&state.store.received_dir(), &safe_name);
    move_file_cross_device(&part_path, &final_path)
        .await
        .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;
    let _ = tokio::fs::remove_file(&meta_path).await;

    let now = Utc::now().to_rfc3339();
    let item = TransferItem {
        id: safe_id,
        sender_id: meta.sender_id,
        sender_name: meta.sender_name,
        kind: ItemKind::File,
        text_content: None,
        file_name: Some(safe_name),
        file_size: Some(actual_size),
        sha256: Some(actual_sha),
        mime_type: meta.mime_type,
        local_path: Some(final_path.to_string_lossy().to_string()),
        direction: Direction::Incoming,
        status: SyncStatus::Synced,
        created_at: meta.created_at.unwrap_or_else(|| now.clone()),
        synced_at: Some(now),
    };

    let (stored, _) = state
        .store
        .add_item(item)
        .await
        .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;

    Ok(Json(PushResponse {
        ok: true,
        ack_id: stored.id.clone(),
        item: SyncItemDto::from(&stored),
    }))
}
