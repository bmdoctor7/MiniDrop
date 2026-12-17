package com.minidrop.app.model

import kotlinx.serialization.SerialName
import kotlinx.serialization.Serializable

@Serializable
enum class ItemKind {
    @SerialName("text") TEXT,
    @SerialName("file") FILE
}

@Serializable
enum class Direction {
    @SerialName("outgoing") OUTGOING,
    @SerialName("incoming") INCOMING
}

@Serializable
enum class SyncStatus {
    @SerialName("pending") PENDING,
    @SerialName("synced") SYNCED
}

@Serializable
data class TransferItem(
    val id: String,
    @SerialName("sender_id") val senderId: String,
    @SerialName("sender_name") val senderName: String,
    val kind: ItemKind,
    @SerialName("text_content") val textContent: String? = null,
    @SerialName("file_name") val fileName: String? = null,
    @SerialName("file_size") val fileSize: Long? = null,
    val sha256: String? = null,
    @SerialName("mime_type") val mimeType: String? = null,
    @SerialName("local_path") val localPath: String? = null,
    val direction: Direction,
    val status: SyncStatus,
    @SerialName("created_at") val createdAt: String,
    @SerialName("synced_at") val syncedAt: String? = null
)

@Serializable
data class SyncItemDto(
    val id: String,
    @SerialName("sender_id") val senderId: String,
    @SerialName("sender_name") val senderName: String,
    val kind: ItemKind,
    @SerialName("text_content") val textContent: String? = null,
    @SerialName("file_name") val fileName: String? = null,
    @SerialName("file_size") val fileSize: Long? = null,
    val sha256: String? = null,
    @SerialName("mime_type") val mimeType: String? = null,
    val direction: Direction,
    val status: SyncStatus,
    @SerialName("created_at") val createdAt: String,
    @SerialName("synced_at") val syncedAt: String? = null
)

@Serializable
data class DiscoveryBeacon(
    val magic: String,
    @SerialName("device_id") val deviceId: String,
    @SerialName("device_name") val deviceName: String,
    val platform: String,
    @SerialName("http_port") val httpPort: Int
)

@Serializable
data class DeviceInfoDto(
    @SerialName("device_id") val deviceId: String,
    @SerialName("device_name") val deviceName: String,
    val platform: String,
    @SerialName("http_port") val httpPort: Int,
    @SerialName("discovery_port") val discoveryPort: Int,
    @SerialName("lan_ips") val lanIps: List<String> = emptyList()
)

@Serializable
data class AckRequest(
    val ids: List<String>,
    @SerialName("receiver_id") val receiverId: String
)

@Serializable
data class AckResponse(
    val ok: Boolean,
    @SerialName("acked_count") val ackedCount: Int
)

@Serializable
data class PushTextRequest(
    val id: String? = null,
    @SerialName("sender_id") val senderId: String,
    @SerialName("sender_name") val senderName: String,
    val text: String,
    @SerialName("created_at") val createdAt: String? = null
)

@Serializable
data class PushFileMeta(
    val id: String? = null,
    @SerialName("sender_id") val senderId: String,
    @SerialName("sender_name") val senderName: String,
    @SerialName("file_name") val fileName: String,
    @SerialName("file_size") val fileSize: Long? = null,
    val sha256: String? = null,
    @SerialName("mime_type") val mimeType: String? = null,
    @SerialName("created_at") val createdAt: String? = null
)

@Serializable
data class PushResponse(
    val ok: Boolean,
    @SerialName("ack_id") val ackId: String,
    val item: SyncItemDto
)

@Serializable
data class UploadInitRequest(
    val id: String,
    @SerialName("sender_id") val senderId: String,
    @SerialName("sender_name") val senderName: String,
    @SerialName("file_name") val fileName: String,
    @SerialName("file_size") val fileSize: Long,
    val sha256: String? = null,
    @SerialName("mime_type") val mimeType: String? = null,
    @SerialName("created_at") val createdAt: String? = null
)

@Serializable
data class UploadInitResponse(
    @SerialName("already_completed") val alreadyCompleted: Boolean,
    val offset: Long,
    @SerialName("chunk_size") val chunkSize: Long,
    val item: SyncItemDto? = null
)

@Serializable
data class UploadChunkResponse(
    val ok: Boolean,
    val offset: Long
)

@Serializable
data class UploadConflictResponse(
    val ok: Boolean = false,
    @SerialName("expected_offset") val expectedOffset: Long
)
