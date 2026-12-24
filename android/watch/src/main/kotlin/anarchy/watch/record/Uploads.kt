// Sends the recordings of meetings: piece by piece, each taken off the watch only once the server
// has it, and the bot asked for the record when all are there.
package anarchy.watch.record

import anarchy.watch.Graph
import android.content.Context
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.Job
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext
import java.io.File

object Uploads {
    /** In the folder of a recording, who is asked for the record of it. */
    const val BOT = "bot"

    private var sending: Job? = null

    /** What became of the last try, for the screen: nothing while it is being sent. */
    var waits by mutableStateOf<Boolean?>(null)
        private set

    private fun recordings(context: Context) = File(context.filesDir, "recordings")

    fun folder(
        context: Context,
        conversationId: String,
    ) = File(recordings(context), conversationId)

    /** Sends what waits, unless it is being sent already. What does not get there waits on. */
    fun send(graph: Graph) {
        waits = null
        graph.scope.launch {
            if (sending?.isActive == true) return@launch
            sending =
                launch {
                    val letGo = graph.hold()
                    waits = !sentAll(graph)
                    letGo()
                }
        }
    }

    /** Whether every recording that is over got to the server. */
    private suspend fun sentAll(graph: Graph): Boolean {
        while (true) {
            // Looked for again each time: one may have ended while another was on the way.
            val folder = recordings(graph.context).listFiles()?.firstOrNull { it.name != graph.recorder?.conversationId } ?: return true
            if (!pieces(graph, folder)) return false
            val bot = File(folder, BOT).readText()
            val text = graph.words().app_watch_recorded
            graph.tell { create(listOf(bot), text, folder.name) }
            folder.deleteRecursively()
        }
    }

    private suspend fun pieces(
        graph: Graph,
        folder: File,
    ): Boolean {
        val session = graph.session ?: return false
        val pieces = folder.listFiles().orEmpty().filter { it.extension == "wav" }
        for (piece in pieces.sortedBy { it.name }) {
            val recording = withContext(Dispatchers.IO) { piece.readBytes() }
            session.hear(recording, folder.name) ?: return false
            piece.delete()
        }
        return true
    }
}
