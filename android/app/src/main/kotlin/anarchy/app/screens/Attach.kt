// Choosing what to attach. Only the camera asks a permission, and only when it is chosen.
package anarchy.app.screens

import anarchy.app.MainActivity
import anarchy.app.graph
import anarchy.app.ui.Button
import anarchy.app.ui.Card
import anarchy.app.ui.Look
import anarchy.shared.look.LocalWords
import android.Manifest
import android.content.ContentResolver
import android.content.pm.PackageManager
import android.net.Uri
import android.provider.OpenableColumns
import androidx.activity.compose.rememberLauncherForActivityResult
import androidx.activity.result.PickVisualMediaRequest
import androidx.activity.result.contract.ActivityResultContracts
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.core.content.FileProvider
import okhttp3.MediaType
import okhttp3.RequestBody
import okio.BufferedSink
import okio.source
import java.io.File
import java.io.IOException

/** A file read as it is sent, never whole in memory. */
private class FromDevice(
    private val resolver: ContentResolver,
    private val uri: Uri,
    private val length: Long,
) : RequestBody() {
    override fun contentType(): MediaType? = null

    override fun contentLength() = length

    override fun writeTo(sink: BufferedSink) {
        val input = resolver.openInputStream(uri) ?: throw IOException("the file is gone")
        input.source().use(sink::writeAll)
    }
}

private fun fileOf(
    resolver: ContentResolver,
    uri: Uri,
): Pair<String, RequestBody> {
    var name = uri.lastPathSegment.orEmpty()
    var length = -1L
    resolver.query(uri, arrayOf(OpenableColumns.DISPLAY_NAME, OpenableColumns.SIZE), null, null, null)?.use {
        if (it.moveToFirst()) {
            it.getString(0)?.let { said -> name = said }
            if (!it.isNull(1)) length = it.getLong(1)
        }
    }
    return name to FromDevice(resolver, uri, length)
}

@Composable
fun AttachMenu(
    activity: MainActivity,
    conversationId: String,
    onDone: () -> Unit,
) {
    val w = LocalWords.current

    fun attach(uris: List<Uri>) {
        val files = uris.map { fileOf(activity.contentResolver, it) }
        if (files.isNotEmpty()) activity.graph.tell { attach(conversationId, files) }
        onDone()
    }

    val photos = rememberLauncherForActivityResult(ActivityResultContracts.PickMultipleVisualMedia()) { attach(it) }
    val files = rememberLauncherForActivityResult(ActivityResultContracts.OpenMultipleDocuments()) { attach(it) }
    var taken by rememberSaveable { mutableStateOf<String?>(null) }
    val camera =
        rememberLauncherForActivityResult(ActivityResultContracts.TakePicture()) { done ->
            attach(listOfNotNull(taken?.takeIf { done }?.let(Uri::parse)))
        }

    fun take() {
        // Kept only until the next picture: the server has it then.
        val folder =
            File(activity.cacheDir, "taken").apply {
                deleteRecursively()
                mkdirs()
            }
        val photo = File(folder, "foto-${System.currentTimeMillis()}.jpg")
        val uri = FileProvider.getUriForFile(activity, "${activity.packageName}.files", photo)
        taken = uri.toString()
        camera.launch(uri)
    }

    // The manifest names the camera for the reading of codes, so the camera of the system asks for it too.
    val permission = rememberLauncherForActivityResult(ActivityResultContracts.RequestPermission()) { if (it) take() else onDone() }

    Card {
        Button(
            w.app_takePhoto,
            {
                if (activity.checkSelfPermission(Manifest.permission.CAMERA) == PackageManager.PERMISSION_GRANTED) {
                    take()
                } else {
                    permission.launch(Manifest.permission.CAMERA)
                }
            },
            Modifier.fillMaxWidth(),
        )
        Button(
            w.app_photos,
            { photos.launch(PickVisualMediaRequest(ActivityResultContracts.PickVisualMedia.ImageAndVideo)) },
            Modifier.fillMaxWidth(),
        )
        Button(w.app_files, { files.launch(arrayOf("*/*")) }, Modifier.fillMaxWidth())
        Button(w.cancel, onDone, Modifier.fillMaxWidth(), Look.Quiet)
    }
}
