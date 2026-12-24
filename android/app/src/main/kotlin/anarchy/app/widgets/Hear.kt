// "Ouvir" of a summary: played by the player the car uses, with its notice in the system, where it
// is paused or put away. Only ever started by a touch.
package anarchy.app.widgets

import anarchy.app.car.Library
import android.content.ComponentName
import android.content.Context
import androidx.core.content.ContextCompat
import androidx.media3.common.MediaItem
import androidx.media3.session.MediaController
import androidx.media3.session.SessionToken
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.delay
import kotlinx.coroutines.suspendCancellableCoroutine
import kotlinx.coroutines.withContext
import kotlinx.coroutines.withTimeoutOrNull
import kotlin.coroutines.resume

/** A receiver has some ten seconds. */
private const val PATIENCE_MS = 9_000L
private const val LOOK_MS = 100L

suspend fun hear(
    context: Context,
    piece: String,
) = withContext(Dispatchers.Main) {
    val app = context.applicationContext
    val token = SessionToken(app, ComponentName(app, Library::class.java))
    val built = MediaController.Builder(app, token).buildAsync()
    try {
        withTimeoutOrNull(PATIENCE_MS) {
            suspendCancellableCoroutine { waiting ->
                built.addListener({ waiting.resume(Unit) }, ContextCompat.getMainExecutor(app))
            }
            val player = built.get()
            player.setMediaItem(MediaItem.Builder().setMediaId(piece).build())
            player.prepare()
            player.play()
            // Held until it sounds: only then does the service stay by itself.
            while (!player.isPlaying) delay(LOOK_MS)
        }
    } finally {
        MediaController.releaseFuture(built)
    }
}
