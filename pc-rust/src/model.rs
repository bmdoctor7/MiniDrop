use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ItemKind {
    Text,
    File,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Direction {
    Outgoing,
    Incoming,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum SyncStatus {
    Pending,
    Synced,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TransferItem {
    pub id: String,
    pub sender_id: String,
    pub sender_name: String,
    pub kind: ItemKind,
    pub text_content: Option<String>,
    pub file_name: Option<String>,
    pub file_size: Option<u64>,
    pub sha256: Option<String>,
    pub mime_type: Option<String>,
    pub local_path: Option<String>,
    pub direction: Direction,
    pub status: SyncStatus,
    pub created_at: String,
    pub synced_at: Option<String>,
}

/// Wire DTO sent to peers and Web UI; never leaks `local_path`.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SyncItemDto {
    pub id: String,
    pub sender_id: String,
    pub sender_name: String,
    pub kind: ItemKind,
    pub text_content: Option<String>,
    pub file_name: Option<String>,
    pub file_size: Option<u64>,
    pub sha256: Option<String>,
    pub mime_type: Option<String>,
    pub direction: Direction,
    pub status: SyncStatus,
    pub created_at: String,
    pub synced_at: Option<String>,
}

impl From<&TransferItem> for SyncItemDto {
    fn from(item: &TransferItem) -> Self {
        Self {
            id: item.id.clone(),
            sender_id: item.sender_id.clone(),
            sender_name: item.sender_name.clone(),
            kind: item.kind,
            text_content: item.text_content.clone(),
            file_name: item.file_name.clone(),
            file_size: item.file_size,
            sha256: item.sha256.clone(),
            mime_type: item.mime_type.clone(),
            direction: item.direction,
            status: item.status,
            created_at: item.created_at.clone(),
            synced_at: item.synced_at.clone(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DiscoveredPeer {
    pub device_id: String,
    pub device_name: String,
    pub platform: String,
    pub ip: String,
    pub http_port: u16,
    pub last_seen: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DeviceInfoDto {
    pub device_id: String,
    pub device_name: String,
    pub platform: String,
    pub http_port: u16,
    pub discovery_port: u16,
    pub lan_ips: Vec<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub pair_pin: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub received_dir: Option<String>,
    pub peers: Vec<DiscoveredPeer>,
    #[serde(default)]
    pub phone_connected: bool,
    #[serde(default)]
    pub auto_start: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AckRequest {
    pub ids: Vec<String>,
    pub receiver_id: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AckResponse {
    pub ok: bool,
    pub acked_count: usize,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PushTextRequest {
    pub id: Option<String>,
    pub sender_id: String,
    pub sender_name: String,
    pub text: String,
    pub created_at: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PushFileMeta {
    pub id: Option<String>,
    pub sender_id: String,
    pub sender_name: String,
    pub file_name: String,
    pub file_size: Option<u64>,
    pub sha256: Option<String>,
    pub mime_type: Option<String>,
    pub created_at: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PushResponse {
    pub ok: bool,
    pub ack_id: String,
    pub item: SyncItemDto,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LocalSendTextRequest {
    pub text: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LocalSendPathsRequest {
    pub paths: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LocalSetReceivedDirRequest {
    pub path: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LocalSetAutostartRequest {
    pub enabled: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct UploadInitRequest {
    pub id: String,
    pub sender_id: String,
    pub sender_name: String,
    pub file_name: String,
    pub file_size: u64,
    pub sha256: Option<String>,
    pub mime_type: Option<String>,
    pub created_at: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct UploadInitResponse {
    pub already_completed: bool,
    pub offset: u64,
    pub chunk_size: u64,
    pub item: Option<SyncItemDto>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct UploadChunkResponse {
    pub ok: bool,
    pub offset: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SseEvent {
    pub kind: String,
    pub item_id: Option<String>,
}
