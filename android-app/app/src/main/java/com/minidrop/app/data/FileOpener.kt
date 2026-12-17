package com.minidrop.app.data

import android.app.Activity
import android.content.ActivityNotFoundException
import android.content.ClipData
import android.content.Context
import android.content.Intent
import android.net.Uri
import android.webkit.MimeTypeMap
import androidx.core.content.FileProvider
import com.minidrop.app.model.TransferItem
import java.io.File
import java.util.Locale

object FileOpener {
    private val EXTENSION_MIME_MAP = mapOf(
        "apk" to "application/vnd.android.package-archive",
        "jpg" to "image/jpeg",
        "jpeg" to "image/jpeg",
        "png" to "image/png",
        "webp" to "image/webp",
        "gif" to "image/gif",
        "heic" to "image/heic",
        "svg" to "image/svg+xml",
        "pdf" to "application/pdf",
        "mp4" to "video/mp4",
        "mkv" to "video/x-matroska",
        "mov" to "video/quicktime",
        "mp3" to "audio/mpeg",
        "wav" to "audio/wav",
        "flac" to "audio/flac",
        "m4a" to "audio/mp4",
        "zip" to "application/zip",
        "rar" to "application/vnd.rar",
        "7z" to "application/x-7z-compressed",
        "tar" to "application/x-tar",
        "gz" to "application/gzip",
        "txt" to "text/plain",
        "md" to "text/plain",
        "log" to "text/plain",
        "json" to "application/json",
        "xml" to "text/xml",
        "csv" to "text/csv",
        "html" to "text/html",
        "doc" to "application/msword",
        "docx" to "application/vnd.openxmlformats-officedocument.wordprocessingml.document",
        "xls" to "application/vnd.ms-excel",
        "xlsx" to "application/vnd.openxmlformats-officedocument.spreadsheetml.sheet",
        "ppt" to "application/vnd.ms-powerpoint",
        "pptx" to "application/vnd.openxmlformats-officedocument.presentationml.presentation"
    )

    fun inferMimeFromFileName(fileName: String?): String? {
        if (fileName.isNullOrBlank()) return null
        val ext = fileName.substringAfterLast('.', "")
            .trim()
            .lowercase(Locale.ROOT)
        if (ext.isEmpty() || ext == fileName.lowercase(Locale.ROOT)) return null
        EXTENSION_MIME_MAP[ext]?.let { return it }
        return MimeTypeMap.getSingleton().getMimeTypeFromExtension(ext)
    }

    fun resolveMimeType(
        context: Context,
        fileName: String?,
        hintMime: String?,
        uri: Uri?
    ): String {
        if (!hintMime.isNullOrBlank() &&
            hintMime != "application/octet-stream" &&
            hintMime != "*/*"
        ) {
            return hintMime
        }
        inferMimeFromFileName(fileName)?.let { return it }
        if (uri != null) {
            val resolved = runCatching { context.contentResolver.getType(uri) }.getOrNull()
            if (!resolved.isNullOrBlank() &&
                resolved != "application/octet-stream" &&
                resolved != "*/*"
            ) {
                return resolved
            }
        }
        return "*/*"
    }

    fun resolveOpenableUri(context: Context, localPath: String): Uri? {
        return if (localPath.startsWith("content://")) {
            val uri = Uri.parse(localPath)
            val readable = runCatching {
                context.contentResolver.openAssetFileDescriptor(uri, "r")?.use { true } ?: false
            }.getOrDefault(false)
            if (readable) uri else null
        } else {
            val file = File(localPath)
            if (!file.exists()) return null
            runCatching {
                FileProvider.getUriForFile(context, "${context.packageName}.fileprovider", file)
            }.getOrNull()
        }
    }

    fun openFile(context: Context, item: TransferItem): Result<Unit> {
        val localPath = item.localPath
            ?: return Result.failure(IllegalStateException("文件尚未保存到本地"))
        val uri = resolveOpenableUri(context, localPath)
            ?: return Result.failure(IllegalStateException("文件已被移动或删除"))
        val mime = resolveMimeType(context, item.fileName, item.mimeType, uri)

        val viewIntent = Intent(Intent.ACTION_VIEW).apply {
            setDataAndType(uri, mime)
            addFlags(Intent.FLAG_GRANT_READ_URI_PERMISSION)
            if (context !is Activity) {
                addFlags(Intent.FLAG_ACTIVITY_NEW_TASK)
            }
        }

        return try {
            context.startActivity(viewIntent)
            Result.success(Unit)
        } catch (_: ActivityNotFoundException) {
            val fallbackIntent = Intent(Intent.ACTION_VIEW).apply {
                setDataAndType(uri, "*/*")
                addFlags(Intent.FLAG_GRANT_READ_URI_PERMISSION)
            }
            val chooser = Intent.createChooser(fallbackIntent, "选择打开方式").apply {
                if (context !is Activity) {
                    addFlags(Intent.FLAG_ACTIVITY_NEW_TASK)
                }
            }
            try {
                context.startActivity(chooser)
                Result.success(Unit)
            } catch (_: ActivityNotFoundException) {
                Result.failure(IllegalStateException("未找到可打开该文件的应用"))
            }
        } catch (t: Throwable) {
            Result.failure(t)
        }
    }

    fun shareFile(context: Context, item: TransferItem): Result<Unit> {
        val localPath = item.localPath
            ?: return Result.failure(IllegalStateException("文件尚未保存到本地"))
        val uri = resolveOpenableUri(context, localPath)
            ?: return Result.failure(IllegalStateException("文件已被移动或删除"))
        val mime = resolveMimeType(context, item.fileName, item.mimeType, uri)

        val shareIntent = Intent(Intent.ACTION_SEND).apply {
            type = mime
            putExtra(Intent.EXTRA_STREAM, uri)
            clipData = ClipData.newRawUri(item.fileName ?: "file", uri)
            addFlags(Intent.FLAG_GRANT_READ_URI_PERMISSION)
        }
        val chooser = Intent.createChooser(shareIntent, "分享文件").apply {
            if (context !is Activity) {
                addFlags(Intent.FLAG_ACTIVITY_NEW_TASK)
            }
        }

        return runCatching {
            context.startActivity(chooser)
        }
    }
}
