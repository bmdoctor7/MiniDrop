package com.minidrop.app.data

import android.content.ContentValues
import android.content.Context
import android.net.Uri
import android.os.Build
import android.os.Environment
import android.provider.MediaStore
import android.provider.OpenableColumns
import com.minidrop.app.model.Direction
import com.minidrop.app.model.ItemKind
import com.minidrop.app.model.SyncStatus
import com.minidrop.app.model.TransferItem
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.asStateFlow
import kotlinx.coroutines.sync.Mutex
import kotlinx.coroutines.sync.withLock
import kotlinx.coroutines.withContext
import kotlinx.serialization.encodeToString
import kotlinx.serialization.json.Json
import java.io.File
import java.io.FileOutputStream
import java.io.InputStream
import java.security.MessageDigest
import java.time.Instant
import java.util.UUID

class LocalOutboxStore(private val context: Context) {
    private val json = Json {
        ignoreUnknownKeys = true
        prettyPrint = true
    }
    private val mutex = Mutex()
    private val stateFile = File(context.filesDir, "state.json")
    private val stateTmpFile = File(context.filesDir, "state.json.tmp")
    private val outboxDir = File(context.filesDir, "outbox").apply { mkdirs() }
    private val prefs = context.getSharedPreferences("minidrop_prefs", Context.MODE_PRIVATE)

    private val _items = MutableStateFlow<List<TransferItem>>(loadFromDisk())
    val items: StateFlow<List<TransferItem>> = _items.asStateFlow()

    val deviceId: String by lazy {
        prefs.getString("device_id", null) ?: UUID.randomUUID().toString().also {
            prefs.edit().putString("device_id", it).apply()
        }
    }

    val deviceName: String
        get() = "${Build.MANUFACTURER} ${Build.MODEL}".trim()

    private fun loadFromDisk(): List<TransferItem> {
        if (!stateFile.exists()) return emptyList()
        return runCatching {
            json.decodeFromString<List<TransferItem>>(stateFile.readText())
        }.getOrDefault(emptyList())
    }

    private fun persistLocked(list: List<TransferItem>) {
        stateTmpFile.writeText(json.encodeToString(list))
        if (!stateTmpFile.renameTo(stateFile)) {
            stateTmpFile.copyTo(stateFile, overwrite = true)
            stateTmpFile.delete()
        }
        _items.value = list
    }

    suspend fun hasId(id: String): Boolean = mutex.withLock {
        _items.value.any { it.id == id }
    }

    suspend fun pendingOutgoing(): List<TransferItem> = mutex.withLock {
        _items.value.filter {
            it.direction == Direction.OUTGOING && it.status == SyncStatus.PENDING
        }
    }

    suspend fun addItem(item: TransferItem) = mutex.withLock {
        if (_items.value.any { it.id == item.id }) return@withLock
        persistLocked(_items.value + item)
    }

    suspend fun markSynced(ids: List<String>) = mutex.withLock {
        if (ids.isEmpty()) return@withLock
        val now = Instant.now().toString()
        val idSet = ids.toSet()
        var changed = false
        val updated = _items.value.map { item ->
            if (item.direction == Direction.OUTGOING &&
                item.status == SyncStatus.PENDING &&
                item.id in idSet
            ) {
                changed = true
                item.copy(status = SyncStatus.SYNCED, syncedAt = now)
            } else {
                item
            }
        }
        if (changed) persistLocked(updated)
    }

    suspend fun deleteItem(id: String) = mutex.withLock {
        val target = _items.value.firstOrNull { it.id == id } ?: return@withLock
        if (target.direction == Direction.OUTGOING && target.localPath != null) {
            runCatching { File(target.localPath).delete() }
        }
        persistLocked(_items.value.filterNot { it.id == id })
    }

    suspend fun clearHistory() = mutex.withLock {
        for (item in _items.value) {
            if (item.direction == Direction.OUTGOING && item.localPath != null) {
                runCatching { File(item.localPath).delete() }
            }
        }
        persistLocked(emptyList())
    }

    suspend fun enqueueText(text: String): TransferItem {
        val item = TransferItem(
            id = UUID.randomUUID().toString(),
            senderId = deviceId,
            senderName = deviceName,
            kind = ItemKind.TEXT,
            textContent = text,
            mimeType = "text/plain",
            direction = Direction.OUTGOING,
            status = SyncStatus.PENDING,
            createdAt = Instant.now().toString()
        )
        addItem(item)
        return item
    }

    suspend fun enqueueUriFile(uri: Uri): TransferItem = withContext(Dispatchers.IO) {
        val id = UUID.randomUUID().toString()
        val rawName = resolveDisplayName(uri) ?: "file_$id.bin"
        val safeName = sanitizeFilename(rawName)
        val mime = context.contentResolver.getType(uri)
        val destFile = File(outboxDir, "${id}_$safeName")

        val digest = MessageDigest.getInstance("SHA-256")
        var totalSize = 0L

        context.contentResolver.openInputStream(uri)?.use { input ->
            FileOutputStream(destFile).use { output ->
                val buf = ByteArray(64 * 1024)
                while (true) {
                    val n = input.read(buf)
                    if (n <= 0) break
                    output.write(buf, 0, n)
                    digest.update(buf, 0, n)
                    totalSize += n
                }
            }
        } ?: error("Cannot open URI: $uri")

        val shaHex = digest.digest().joinToString("") { "%02x".format(it) }
        val item = TransferItem(
            id = id,
            senderId = deviceId,
            senderName = deviceName,
            kind = ItemKind.FILE,
            fileName = safeName,
            fileSize = totalSize,
            sha256 = shaHex,
            mimeType = mime,
            localPath = destFile.absolutePath,
            direction = Direction.OUTGOING,
            status = SyncStatus.PENDING,
            createdAt = Instant.now().toString()
        )
        addItem(item)
        item
    }

    suspend fun saveDownloadedStreamToDownloads(
        fileName: String,
        mimeType: String?,
        expectedSha256: String?,
        inputStream: InputStream
    ): Pair<String, Long> = withContext(Dispatchers.IO) {
        val safeName = sanitizeFilename(fileName)
        val tmpFile = File(context.cacheDir, "dl_${UUID.randomUUID()}_$safeName")
        val digest = MessageDigest.getInstance("SHA-256")
        var totalSize = 0L

        try {
            FileOutputStream(tmpFile).use { out ->
                val buf = ByteArray(64 * 1024)
                while (true) {
                    val n = inputStream.read(buf)
                    if (n <= 0) break
                    out.write(buf, 0, n)
                    digest.update(buf, 0, n)
                    totalSize += n
                }
            }

            val actualSha = digest.digest().joinToString("") { "%02x".format(it) }
            if (!expectedSha256.isNullOrBlank() &&
                !expectedSha256.equals(actualSha, ignoreCase = true)
            ) {
                error("SHA-256 mismatch: expected=$expectedSha256 actual=$actualSha")
            }

            val savedPath = writeToPublicDownloads(tmpFile, safeName, mimeType)
            savedPath to totalSize
        } finally {
            tmpFile.delete()
        }
    }

    fun getDownloadPartFile(itemId: String): File {
        val safeId = itemId.replace(Regex("[^A-Za-z0-9_-]"), "_")
        return File(context.cacheDir, "dl_part_$safeId.part")
    }

    suspend fun finalizeDownloadedPart(
        partFile: File,
        fileName: String,
        mimeType: String?,
        expectedSha256: String?
    ): Pair<String, Long> = withContext(Dispatchers.IO) {
        val safeName = sanitizeFilename(fileName)
        val digest = MessageDigest.getInstance("SHA-256")
        var totalSize = 0L

        partFile.inputStream().use { input ->
            val buf = ByteArray(64 * 1024)
            while (true) {
                val n = input.read(buf)
                if (n <= 0) break
                digest.update(buf, 0, n)
                totalSize += n
            }
        }

        val actualSha = digest.digest().joinToString("") { "%02x".format(it) }
        if (!expectedSha256.isNullOrBlank() &&
            !expectedSha256.equals(actualSha, ignoreCase = true)
        ) {
            partFile.delete()
            error("SHA-256 mismatch: expected=$expectedSha256 actual=$actualSha")
        }

        val savedPath = writeToPublicDownloads(partFile, safeName, mimeType)
        partFile.delete()
        savedPath to totalSize
    }

    private fun writeToPublicDownloads(
        sourceFile: File,
        safeName: String,
        mimeType: String?
    ): String {
        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.Q) {
            val resolver = context.contentResolver
            val effectiveMime = if (!mimeType.isNullOrBlank() && mimeType != "application/octet-stream") {
                mimeType
            } else {
                FileOpener.inferMimeFromFileName(safeName) ?: "application/octet-stream"
            }
            val values = ContentValues().apply {
                put(MediaStore.Downloads.DISPLAY_NAME, safeName)
                put(MediaStore.Downloads.MIME_TYPE, effectiveMime)
                put(MediaStore.Downloads.RELATIVE_PATH, Environment.DIRECTORY_DOWNLOADS + "/MiniDrop")
                put(MediaStore.Downloads.IS_PENDING, 1)
            }
            var uri = runCatching {
                resolver.insert(MediaStore.Downloads.EXTERNAL_CONTENT_URI, values)
            }.getOrNull()
            if (uri == null && effectiveMime != "application/octet-stream") {
                values.put(MediaStore.Downloads.MIME_TYPE, "application/octet-stream")
                uri = runCatching {
                    resolver.insert(MediaStore.Downloads.EXTERNAL_CONTENT_URI, values)
                }.getOrNull()
            }
            if (uri != null) {
                resolver.openOutputStream(uri)?.use { out ->
                    sourceFile.inputStream().use { it.copyTo(out) }
                }
                values.clear()
                values.put(MediaStore.Downloads.IS_PENDING, 0)
                resolver.update(uri, values, null, null)
                return uri.toString()
            }
        }

        val fallbackDir = File(
            context.getExternalFilesDir(Environment.DIRECTORY_DOWNLOADS) ?: context.filesDir,
            "MiniDrop"
        ).apply { mkdirs() }
        val dest = File(fallbackDir, safeName)
        sourceFile.copyTo(dest, overwrite = true)
        return dest.absolutePath
    }

    private fun resolveDisplayName(uri: Uri): String? {
        if (uri.scheme == "content") {
            context.contentResolver.query(uri, null, null, null, null)?.use { cursor ->
                val idx = cursor.getColumnIndex(OpenableColumns.DISPLAY_NAME)
                if (idx >= 0 && cursor.moveToFirst()) {
                    return cursor.getString(idx)
                }
            }
        }
        return uri.lastPathSegment
    }

    private fun sanitizeFilename(name: String): String {
        val cleaned = name.substringAfterLast('/').substringAfterLast('\\')
            .replace(Regex("[<>:\"/\\\\|?*\\x00-\\x1F]"), "_")
            .trim('.')
            .trim()
        return cleaned.ifEmpty { "file.bin" }
    }
}
