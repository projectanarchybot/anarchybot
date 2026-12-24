// A meeting in the room, recorded in pieces that are kept as they are made, so that nothing is lost
// without a network or when the watch ends the app.
package anarchy.watch.record

import anarchy.shared.state.newId
import anarchy.shared.voice.Capture
import anarchy.watch.Graph
import android.content.Context
import java.io.File
import kotlin.concurrent.thread

/** Long enough for the server to take it as a long recording, small enough to be sent again. */
private const val PIECE_MS = 150_000L
private const val LOOK_MS = 200L

/** Records until `finish`, for the bot that will write the record of it. */
class Recorder(
    private val context: Context,
    private val graph: Graph,
    agentId: String,
) {
    /** The conversation the recording will be sent to, which is also the name of its folder. */
    val conversationId = newId()
    val since = System.currentTimeMillis()

    @Volatile private var on = true

    private val worker: Thread

    init {
        val folder = Uploads.folder(context, conversationId)
        folder.mkdirs()
        File(folder, Uploads.BOT).writeText(agentId)
        Listening.start(context)
        worker =
            thread {
                var number = 0
                while (on) {
                    val capture = Capture.open() ?: break
                    val until = System.currentTimeMillis() + PIECE_MS
                    while (on && System.currentTimeMillis() < until) Thread.sleep(LOOK_MS)
                    capture.stop()?.let { File(folder, "%04d.wav".format(number++)).writeBytes(it) }
                }
            }
    }

    fun finish() {
        on = false
        worker.join()
        Listening.stop(context)
        graph.recorder = null
        Uploads.send(graph)
    }
}
