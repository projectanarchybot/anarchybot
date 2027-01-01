// What another app hands over with "share": read once, checked and kept in the cache until the person
// says what to do with it. Nothing is given back to that app.
package anarchy.app

import android.content.ContentResolver
import android.content.Context
import android.content.Intent
import android.net.Uri
import android.os.Bundle
import android.provider.OpenableColumns
import androidx.core.content.IntentCompat
import java.io.File
import java.io.IOException

/** As the server holds them to (crates/core/src/attachments.rs and crates/store/src/attachments.rs). */
private const val LARGEST_FILE = 25L * 1024 * 1024
private const val MOST_FILES = 100
private const val LONGEST_TEXT = 100_000
private const val LONGEST_NAME = 120

/** How long a copy stays, longer than any sending of it takes. */
private const val KEPT_MS = 24 * 60 * 60 * 1000L
private const val PIECE = 64 * 1024

class Shared(
    val text: String,
    val files: List<File>,
    /** Why something was left out, as the server names its refusals. */
    val refused: String?,
    /** The bot chosen in the list of the system, when one was. */
    val bot: String? = null,
)

/** As it is written down with the screen: the files are copies in the cache, which outlast the process. */
fun Shared.written() =
    Bundle().apply {
        putString("text", text)
        putStringArray("files", files.map { it.path }.toTypedArray())
        putString("refused", refused)
        putString("bot", bot)
    }

fun sharedOf(written: Bundle) =
    Shared(
        written.getString("text").orEmpty(),
        written
            .getStringArray("files")
            .orEmpty()
            .map(::File)
            .filter { it.exists() },
        written.getString("refused"),
        written.getString("bot"),
    )

fun Intent.shares() = action == Intent.ACTION_SEND || action == Intent.ACTION_SEND_MULTIPLE

/** Reads files, so never on the thread of the screen. */
fun Context.readShared(intent: Intent): Shared {
    val body =
        intent
            .getCharSequenceExtra(Intent.EXTRA_TEXT)
            ?.toString()
            .orEmpty()
            .trim()
    val subject =
        intent
            .getCharSequenceExtra(Intent.EXTRA_SUBJECT)
            ?.toString()
            .orEmpty()
            .trim()
    val text = listOf(subject.takeUnless { it in body }.orEmpty(), body).filter { it.isNotEmpty() }.joinToString("\n")
    val given =
        if (intent.action == Intent.ACTION_SEND) {
            listOfNotNull(IntentCompat.getParcelableExtra(intent, Intent.EXTRA_STREAM, Uri::class.java))
        } else {
            IntentCompat.getParcelableArrayListExtra(intent, Intent.EXTRA_STREAM, Uri::class.java).orEmpty()
        }

    val kept = File(cacheDir, "shared")
    val now = System.currentTimeMillis()
    kept.listFiles()?.filter { now - it.lastModified() > KEPT_MS }?.forEach { it.deleteRecursively() }
    var refused = if (given.size > MOST_FILES) "full" else null
    val files =
        given.take(MOST_FILES).filter { fromOutside(it) }.mapIndexedNotNull { at, uri ->
            // A folder for each, so that two files of one name both stay.
            val folder = File(kept, "$now/$at").apply { mkdirs() }
            // Another app answers here, and may fail in any way.
            runCatching { keep(uri, folder) }
                .onSuccess { if (it == null) refused = "tooBig" }
                .onFailure { refused = "missing" }
                .getOrNull()
        }
    return Shared(text.take(LONGEST_TEXT), files, refused, intent.sharedWith())
}

/** Only what another app gives by an address of its own: never a path, nor what is of this app. */
private fun Context.fromOutside(uri: Uri): Boolean =
    uri.scheme == ContentResolver.SCHEME_CONTENT &&
        !uri.authority
            .orEmpty()
            .substringAfterLast('@')
            .startsWith(packageName)

/** The copy, or nothing when it is larger than the server takes. */
private fun Context.keep(
    uri: Uri,
    folder: File,
): File? {
    var name = ""
    contentResolver.query(uri, arrayOf(OpenableColumns.DISPLAY_NAME), null, null, null)?.use {
        if (it.moveToFirst()) name = it.getString(0).orEmpty()
    }
    val file = File(folder, safe(name))
    val input = contentResolver.openInputStream(uri) ?: throw IOException("nothing to read")
    input.use { from ->
        file.outputStream().use { to ->
            val piece = ByteArray(PIECE)
            var total = 0L
            while (true) {
                val read = from.read(piece)
                if (read < 0) return file
                total += read
                if (total > LARGEST_FILE) break
                to.write(piece, 0, read)
            }
        }
    }
    file.delete()
    return null
}

/** A name that stays inside its folder, its ending kept. */
private fun safe(name: String): String =
    name
        .substringAfterLast('/')
        .filterNot { it.isISOControl() }
        .trim()
        .trimStart('.')
        .takeLast(LONGEST_NAME)
        .ifEmpty { "file" }
