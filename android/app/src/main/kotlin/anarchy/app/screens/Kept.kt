// The files the server keeps for the person: choosing more of them from the phone, and opening one
// with whatever app of the phone reads it.
package anarchy.app.screens

import anarchy.app.MainActivity
import anarchy.app.graph
import anarchy.shared.state.Session
import android.content.ActivityNotFoundException
import android.content.Intent
import android.webkit.MimeTypeMap
import androidx.activity.compose.rememberLauncherForActivityResult
import androidx.activity.result.contract.ActivityResultContracts
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.core.content.FileProvider
import okhttp3.RequestBody
import java.io.File

/** How the files being sent go, and the way to choose more. */
class Adding(
    val busy: Boolean,
    /** Why the last one did not arrive, empty when all did. */
    val failure: String,
    val choose: () -> Unit,
)

/** `send` sends one file and says why it did not arrive, nothing when it did. */
@Composable
fun rememberAdding(
    activity: MainActivity,
    send: suspend Session.(String, RequestBody) -> String?,
): Adding {
    var sending by remember { mutableIntStateOf(0) }
    var failure by remember { mutableStateOf("") }
    val chooser =
        rememberLauncherForActivityResult(ActivityResultContracts.OpenMultipleDocuments()) { uris ->
            failure = ""
            uris.map { fileOf(activity.contentResolver, it) }.forEach { (name, body) ->
                sending += 1
                activity.graph.tell {
                    send(name, body)?.let { failure = it }
                    sending -= 1
                }
            }
        }
    return Adding(sending > 0, failure) { chooser.launch(arrayOf("*/*")) }
}

/** Brings the file and hands it to the app of the phone that opens its kind. Only the last one stays. */
fun openKept(
    activity: MainActivity,
    path: String,
    name: String,
) {
    activity.graph.tell {
        val folder =
            File(activity.cacheDir, "opened").apply {
                deleteRecursively()
                mkdirs()
            }
        val file = File(folder, File(name).name)
        if (!download(path, file)) return@tell
        val uri = FileProvider.getUriForFile(activity, "${activity.packageName}.files", file)
        val kind = MimeTypeMap.getSingleton().getMimeTypeFromExtension(file.extension.lowercase()) ?: "*/*"
        val view = Intent(Intent.ACTION_VIEW).setDataAndType(uri, kind).addFlags(Intent.FLAG_GRANT_READ_URI_PERMISSION)
        try {
            activity.startActivity(view)
        } catch (_: ActivityNotFoundException) {
            // Nothing on the phone reads this kind: the file is not shown anywhere else.
            file.delete()
        }
    }
}
