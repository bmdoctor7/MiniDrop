package com.minidrop.app.network

import com.minidrop.app.data.LocalOutboxStore
import com.minidrop.app.model.AckRequest
import com.minidrop.app.model.DeviceInfoDto
import com.minidrop.app.model.Direction
import com.minidrop.app.model.ItemKind
import com.minidrop.app.model.PushResponse
import com.minidrop.app.model.PushTextRequest
import com.minidrop.app.model.SyncItemDto
import com.minidrop.app.model.SyncStatus
import com.minidrop.app.model.TransferItem
import com.minidrop.app.model.UploadChunkResponse
import com.minidrop.app.model.UploadConflictResponse
import com.minidrop.app.model.UploadInitRequest
import com.minidrop.app.model.UploadInitResponse
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.withContext
import kotlinx.serialization.encodeToString
import kotlinx.serialization.json.Json
import okhttp3.MediaType.Companion.toMediaType
import okhttp3.OkHttpClient
import okhttp3.Request
import okhttp3.RequestBody.Companion.toRequestBody
import java.io.File
import java.io.FileOutputStream
import java.io.RandomAccessFile
import java.time.Instant
import java.util.concurrent.TimeUnit

data class SyncResult(
    val pulledCount: Int,
    val pushedCount: Int,
    val peerName: String
)

class SyncClient(private val store: LocalOutboxStore) {
    private val json = Json { ignoreUnknownKeys = true }
    private val jsonMedia = "application/json; charset=utf-8".toMediaType()
    private val octetMedia = "application/octet-stream".toMediaType()
    private val client = OkHttpClient.Builder()
        .connectTimeout(4, TimeUnit.SECONDS)
        .readTimeout(120, TimeUnit.SECONDS)
        .writeTimeout(120, TimeUnit.SECONDS)
        .build()

    suspend fun syncWithPeer(
        endpoint: PeerEndpoint,
        onProgress: (String) -> Unit = {}
    ): Result<SyncResult> = withContext(Dispatchers.IO) {
        runCatching {
            val base = endpoint.baseUrl
            val token = endpoint.pin
            require(endpoint.host.isNotBlank() && token.isNotBlank()) {
                "Missing PC IP or pairing PIN"
            }

            // Verify peer connectivity and fetch device info
            val infoReq = Request.Builder()
                .url("$base/api/v1/info")
                .header("X-MiniDrop-Token", token)
                .get()
                .build()
            val peerInfo = client.newCall(infoReq).execute().use { resp ->
                if (!resp.isSuccessful) error("Info HTTP ${resp.code}")
                json.decodeFromString<DeviceInfoDto>(resp.body?.string() ?: "{}")
            }

            // 1. Pull pending items from PC
            val pendingReq = Request.Builder()
                .url("$base/api/v1/sync/pending")
                .header("X-MiniDrop-Token", token)
                .get()
                .build()
            val pendingList = client.newCall(pendingReq).execute().use { resp ->
                if (resp.code == 401) error("PIN mismatch (HTTP 401)")
                if (!resp.isSuccessful) error("Pending HTTP ${resp.code}")
                json.decodeFromString<List<SyncItemDto>>(resp.body?.string() ?: "[]")
            }

            var pulled = 0
            val ackIds = mutableListOf<String>()

            for (dto in pendingList) {
                if (store.hasId(dto.id)) {
                    ackIds.add(dto.id)
                    continue
                }
                val now = Instant.now().toString()
                when (dto.kind) {
                    ItemKind.TEXT -> {
                        store.addItem(
                            TransferItem(
                                id = dto.id,
                                senderId = dto.senderId,
                                senderName = dto.senderName,
                                kind = ItemKind.TEXT,
                                textContent = dto.textContent,
                                mimeType = dto.mimeType,
                                direction = Direction.INCOMING,
                                status = SyncStatus.SYNCED,
                                createdAt = dto.createdAt,
                                syncedAt = now
                            )
                        )
                        ackIds.add(dto.id)
                        pulled++
                    }

                    ItemKind.FILE -> {
                        val (savedPath, savedSize) = resumableDownloadFile(
                            base = base,
                            token = token,
                            dto = dto,
                            onProgress = onProgress
                        )
                        store.addItem(
                            TransferItem(
                                id = dto.id,
                                senderId = dto.senderId,
                                senderName = dto.senderName,
                                kind = ItemKind.FILE,
                                fileName = dto.fileName,
                                fileSize = savedSize,
                                sha256 = dto.sha256,
                                mimeType = dto.mimeType,
                                localPath = savedPath,
                                direction = Direction.INCOMING,
                                status = SyncStatus.SYNCED,
                                createdAt = dto.createdAt,
                                syncedAt = now
                            )
                        )
                        ackIds.add(dto.id)
                        pulled++
                    }
                }
            }

            if (ackIds.isNotEmpty()) {
                val ackPayload = json.encodeToString(
                    AckRequest(ids = ackIds, receiverId = store.deviceId)
                )
                val ackReq = Request.Builder()
                    .url("$base/api/v1/sync/ack")
                    .header("X-MiniDrop-Token", token)
                    .post(ackPayload.toRequestBody(jsonMedia))
                    .build()
                client.newCall(ackReq).execute().use { resp ->
                    if (!resp.isSuccessful) error("ACK HTTP ${resp.code}")
                }
            }

            // 2. Push local pending outgoing items to PC
            val outgoing = store.pendingOutgoing()
            val pushedIds = mutableListOf<String>()
            for (item in outgoing) {
                when (item.kind) {
                    ItemKind.TEXT -> {
                        val txt = item.textContent ?: continue
                        val payload = json.encodeToString(
                            PushTextRequest(
                                id = item.id,
                                senderId = item.senderId,
                                senderName = item.senderName,
                                text = txt,
                                createdAt = item.createdAt
                            )
                        )
                        val req = Request.Builder()
                            .url("$base/api/v1/sync/push/text")
                            .header("X-MiniDrop-Token", token)
                            .post(payload.toRequestBody(jsonMedia))
                            .build()
                        client.newCall(req).execute().use { resp ->
                            if (!resp.isSuccessful) error("Push text HTTP ${resp.code}")
                            val res = json.decodeFromString<PushResponse>(resp.body?.string() ?: "{}")
                            if (res.ok) pushedIds.add(item.id)
                        }
                    }

                    ItemKind.FILE -> {
                        val path = item.localPath ?: continue
                        val file = File(path)
                        if (!file.exists()) continue

                        resumableUploadFile(
                            base = base,
                            token = token,
                            item = item,
                            file = file,
                            onProgress = onProgress
                        )
                        pushedIds.add(item.id)
                    }
                }
            }

            if (pushedIds.isNotEmpty()) {
                store.markSynced(pushedIds)
            }

            SyncResult(
                pulledCount = pulled,
                pushedCount = pushedIds.size,
                peerName = peerInfo.deviceName
            )
        }
    }

    private suspend fun resumableDownloadFile(
        base: String,
        token: String,
        dto: SyncItemDto,
        onProgress: (String) -> Unit
    ): Pair<String, Long> {
        val fileName = dto.fileName ?: "${dto.id}.bin"
        val partFile = store.getDownloadPartFile(dto.id)
        val existing = if (partFile.exists()) partFile.length() else 0L
        val expectedTotal = dto.fileSize ?: 0L

        val reqBuilder = Request.Builder()
            .url("$base/api/v1/files/${dto.id}")
            .header("X-MiniDrop-Token", token)
            .get()
        if (existing > 0L) {
            reqBuilder.header("Range", "bytes=$existing-")
        }

        client.newCall(reqBuilder.build()).execute().use { resp ->
            if (resp.code != 416) {
                if (!resp.isSuccessful) error("File download HTTP ${resp.code}")
                val append = resp.code == 206 && existing > 0L
                var downloaded = if (append) existing else 0L
                val bodyStream = resp.body?.byteStream() ?: error("Empty file body")

                FileOutputStream(partFile, append).use { out ->
                    val buf = ByteArray(64 * 1024)
                    var lastReportBytes = downloaded
                    while (true) {
                        val n = bodyStream.read(buf)
                        if (n <= 0) break
                        out.write(buf, 0, n)
                        downloaded += n
                        if (expectedTotal > 0L && downloaded - lastReportBytes >= 512 * 1024) {
                            lastReportBytes = downloaded
                            val pct = ((downloaded * 100) / expectedTotal).coerceIn(0, 100)
                            onProgress("正在接收 $fileName ($pct%)")
                        }
                    }
                }
            }
        }

        onProgress("正在校验并保存 $fileName...")
        return store.finalizeDownloadedPart(
            partFile = partFile,
            fileName = fileName,
            mimeType = dto.mimeType,
            expectedSha256 = dto.sha256
        )
    }

    private fun resumableUploadFile(
        base: String,
        token: String,
        item: TransferItem,
        file: File,
        onProgress: (String) -> Unit
    ) {
        val totalSize = file.length()
        val fileName = item.fileName ?: file.name

        val initPayload = json.encodeToString(
            UploadInitRequest(
                id = item.id,
                senderId = item.senderId,
                senderName = item.senderName,
                fileName = fileName,
                fileSize = totalSize,
                sha256 = item.sha256,
                mimeType = item.mimeType,
                createdAt = item.createdAt
            )
        )
        val initReq = Request.Builder()
            .url("$base/api/v1/sync/upload/init")
            .header("X-MiniDrop-Token", token)
            .post(initPayload.toRequestBody(jsonMedia))
            .build()
        val initData = client.newCall(initReq).execute().use { resp ->
            if (!resp.isSuccessful) error("Upload init HTTP ${resp.code}")
            json.decodeFromString<UploadInitResponse>(resp.body?.string() ?: "{}")
        }

        if (initData.alreadyCompleted) {
            return
        }

        var offset = initData.offset
        val chunkSize = initData.chunkSize.coerceAtLeast(64 * 1024L).toInt()
        val buf = ByteArray(chunkSize)

        RandomAccessFile(file, "r").use { raf ->
            while (offset < totalSize) {
                raf.seek(offset)
                val remaining = (totalSize - offset).coerceAtMost(chunkSize.toLong()).toInt()
                raf.readFully(buf, 0, remaining)

                val pct = if (totalSize > 0L) ((offset * 100) / totalSize).coerceIn(0, 100) else 100
                onProgress("正在上传 $fileName ($pct%)")

                val putReq = Request.Builder()
                    .url("$base/api/v1/sync/upload/${item.id}?offset=$offset")
                    .header("X-MiniDrop-Token", token)
                    .put(buf.toRequestBody(octetMedia, 0, remaining))
                    .build()

                client.newCall(putReq).execute().use { resp ->
                    if (resp.code == 409) {
                        val conflict = json.decodeFromString<UploadConflictResponse>(
                            resp.body?.string() ?: "{}"
                        )
                        offset = conflict.expectedOffset
                    } else {
                        if (!resp.isSuccessful) error("Upload chunk HTTP ${resp.code}")
                        val ack = json.decodeFromString<UploadChunkResponse>(
                            resp.body?.string() ?: "{}"
                        )
                        offset = ack.offset
                    }
                }
            }
        }

        onProgress("正在校验 $fileName...")
        val compReq = Request.Builder()
            .url("$base/api/v1/sync/upload/${item.id}/complete")
            .header("X-MiniDrop-Token", token)
            .post(ByteArray(0).toRequestBody(null))
            .build()
        client.newCall(compReq).execute().use { resp ->
            if (!resp.isSuccessful) error("Upload complete HTTP ${resp.code}")
            val parsed = json.decodeFromString<PushResponse>(resp.body?.string() ?: "{}")
            if (!parsed.ok) error("Upload complete rejected")
        }
    }
}
