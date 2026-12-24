// "Autorizar" and "Recusar" touched on a notice.
package anarchy.app.notify

import anarchy.app.graph
import android.app.KeyguardManager
import android.content.BroadcastReceiver
import android.content.Context
import android.content.Intent
import kotlinx.coroutines.CompletableDeferred
import kotlinx.coroutines.launch
import kotlinx.coroutines.withTimeoutOrNull

/** A receiver has some ten seconds. */
private const val PATIENCE_MS = 8_000L

/** Not exported: only the notices of the app reach it. */
class AnswerReceiver : BroadcastReceiver() {
    override fun onReceive(
        context: Context,
        intent: Intent,
    ) {
        val approvalId = intent.getStringExtra(APPROVAL) ?: return
        val answer = intent.getStringExtra(ANSWER)?.takeIf { it == "once" || it == "refuse" } ?: return
        val tag = intent.getStringExtra(TAG) ?: return
        val graph = context.graph
        val session = graph.session ?: return
        // Older systems do not ask for the unlock by themselves: the notice stays and nothing is said.
        if (context.getSystemService(KeyguardManager::class.java).isDeviceLocked) return

        val letGo = graph.hold()
        val done = goAsync()
        graph.scope.launch {
            val reply = CompletableDeferred<String?>()
            session.answer(approvalId, answer, done = reply::complete)
            val failed = withTimeoutOrNull(PATIENCE_MS) { reply.await() ?: "" }
            val words = graph.words()
            if (failed == "") {
                Notices.cancel(context, tag)
            } else {
                // Not taken, or no answer in time: the app says how it stands.
                val why = failed?.let { words.refusal[it] } ?: words.unreachable
                Notices.show(context, words, Notice(tag, words.app_openNotice, why, intent.getStringExtra(PLACE) ?: "#/"))
            }
            letGo()
            done.finish()
        }
    }

    companion object {
        const val APPROVAL = "approval"
        const val ANSWER = "answer"
        const val TAG = "tag"
        const val PLACE = "place"
    }
}
