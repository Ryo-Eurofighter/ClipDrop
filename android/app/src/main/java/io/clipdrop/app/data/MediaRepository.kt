package io.clipdrop.app.data

import android.content.ContentUris
import android.content.ContentValues
import android.content.Context
import android.net.Uri
import android.os.Environment
import android.provider.MediaStore
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow
import java.io.InputStream

object MediaRepository {
    const val ALBUM_FOLDER = "DCIM/ClipDrop"

    private val _mediaVersion = MutableStateFlow(0L)
    val mediaVersion: StateFlow<Long> = _mediaVersion

    fun notifyChanged() {
        _mediaVersion.value = _mediaVersion.value + 1
    }

    fun isVideoMime(mime: String, filename: String): Boolean {
        if (mime.startsWith("video/", ignoreCase = true)) return true
        val lower = filename.lowercase()
        return lower.endsWith(".mp4") || lower.endsWith(".mov") ||
            lower.endsWith(".mkv") || lower.endsWith(".webm")
    }

    fun isSupportedFilename(filename: String): Boolean {
        val lower = filename.lowercase()
        val exts = listOf(".mp4", ".mov", ".mkv", ".webm", ".png", ".jpg", ".jpeg", ".webp", ".gif")
        return exts.any { lower.endsWith(it) }
    }

    fun saveIncomingStream(
        context: Context,
        filename: String,
        mimeType: String,
        input: InputStream,
        expectedLength: Long
    ): Pair<Uri, Long> {
        val safeName = filename
            .replace(Regex("[\\\\/:*?\"<>|]"), "_")
            .ifBlank { "clip_${System.currentTimeMillis()}.mp4" }

        val isVideo = isVideoMime(mimeType, safeName)
        val normalizedMime = when {
            mimeType.isNotBlank() && mimeType != "application/octet-stream" -> mimeType
            isVideo -> "video/mp4"
            safeName.lowercase().endsWith(".png") -> "image/png"
            safeName.lowercase().endsWith(".webp") -> "image/webp"
            else -> "image/jpeg"
        }

        val collection = if (isVideo) {
            MediaStore.Video.Media.getContentUri(MediaStore.VOLUME_EXTERNAL_PRIMARY)
        } else {
            MediaStore.Images.Media.getContentUri(MediaStore.VOLUME_EXTERNAL_PRIMARY)
        }

        val values = ContentValues().apply {
            put(MediaStore.MediaColumns.DISPLAY_NAME, safeName)
            put(MediaStore.MediaColumns.MIME_TYPE, normalizedMime)
            put(MediaStore.MediaColumns.RELATIVE_PATH, "${Environment.DIRECTORY_DCIM}/ClipDrop")
            put(MediaStore.MediaColumns.IS_PENDING, 1)
        }

        val resolver = context.contentResolver
        val uri = resolver.insert(collection, values)
            ?: throw IllegalStateException("MediaStore insert returned null")

        var totalWritten = 0L
        try {
            resolver.openOutputStream(uri)?.use { out ->
                val buffer = ByteArray(64 * 1024)
                var remaining = expectedLength
                while (remaining > 0) {
                    val toRead = minOf(buffer.size.toLong(), remaining).toInt()
                    val read = input.read(buffer, 0, toRead)
                    if (read == -1) break
                    out.write(buffer, 0, read)
                    totalWritten += read
                    remaining -= read
                }
                out.flush()
            } ?: throw IllegalStateException("Cannot open MediaStore output stream")

            val doneValues = ContentValues().apply {
                put(MediaStore.MediaColumns.IS_PENDING, 0)
            }
            resolver.update(uri, doneValues, null, null)
            notifyChanged()
            return uri to totalWritten
        } catch (t: Throwable) {
            resolver.delete(uri, null, null)
            throw t
        }
    }

    fun listClips(context: Context): List<ClipItem> {
        val items = mutableListOf<ClipItem>()
        items.addAll(queryCollection(context, isVideo = true))
        items.addAll(queryCollection(context, isVideo = false))
        return items.sortedByDescending { it.dateAddedSec }
    }

    private fun queryCollection(context: Context, isVideo: Boolean): List<ClipItem> {
        val out = mutableListOf<ClipItem>()
        val collection = if (isVideo) {
            MediaStore.Video.Media.EXTERNAL_CONTENT_URI
        } else {
            MediaStore.Images.Media.EXTERNAL_CONTENT_URI
        }

        val projection = mutableListOf(
            MediaStore.MediaColumns._ID,
            MediaStore.MediaColumns.DISPLAY_NAME,
            MediaStore.MediaColumns.MIME_TYPE,
            MediaStore.MediaColumns.SIZE,
            MediaStore.MediaColumns.DATE_ADDED,
            MediaStore.MediaColumns.RELATIVE_PATH
        )
        if (isVideo) {
            projection.add(MediaStore.Video.Media.DURATION)
        }

        val selection = "${MediaStore.MediaColumns.RELATIVE_PATH} LIKE ?"
        val args = arrayOf("%DCIM/ClipDrop%")
        val sort = "${MediaStore.MediaColumns.DATE_ADDED} DESC"

        context.contentResolver.query(
            collection,
            projection.toTypedArray(),
            selection,
            args,
            sort
        )?.use { cursor ->
            val idCol = cursor.getColumnIndexOrThrow(MediaStore.MediaColumns._ID)
            val nameCol = cursor.getColumnIndexOrThrow(MediaStore.MediaColumns.DISPLAY_NAME)
            val mimeCol = cursor.getColumnIndexOrThrow(MediaStore.MediaColumns.MIME_TYPE)
            val sizeCol = cursor.getColumnIndexOrThrow(MediaStore.MediaColumns.SIZE)
            val dateCol = cursor.getColumnIndexOrThrow(MediaStore.MediaColumns.DATE_ADDED)
            val durCol = if (isVideo) cursor.getColumnIndex(MediaStore.Video.Media.DURATION) else -1

            while (cursor.moveToNext()) {
                val id = cursor.getLong(idCol)
                val uri = ContentUris.withAppendedId(collection, id)
                out.add(
                    ClipItem(
                        id = id,
                        uri = uri,
                        displayName = cursor.getString(nameCol) ?: "clip",
                        mimeType = cursor.getString(mimeCol) ?: if (isVideo) "video/mp4" else "image/jpeg",
                        isVideo = isVideo,
                        sizeBytes = cursor.getLong(sizeCol),
                        dateAddedSec = cursor.getLong(dateCol),
                        durationMs = if (durCol >= 0) cursor.getLong(durCol) else 0L
                    )
                )
            }
        }
        return out
    }

    fun deleteClip(context: Context, item: ClipItem): Boolean {
        return try {
            val rows = context.contentResolver.delete(item.uri, null, null)
            if (rows > 0) notifyChanged()
            rows > 0
        } catch (_: Throwable) {
            false
        }
    }

    fun deleteAll(context: Context): Int {
        var count = 0
        for (item in listClips(context)) {
            if (deleteClip(context, item)) count++
        }
        notifyChanged()
        return count
    }
}
