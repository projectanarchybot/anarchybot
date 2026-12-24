// "Pode" or "Não" touched on a notice, with the app closed.
package anarchy.watch.notify

import anarchy.watch.graph
import android.content.BroadcastReceiver
import android.content.Context
import android.content.Intent
import kotlinx.coroutines.CompletableDeferred
import kotlinx.coroutines.launch
import kotlinx.coroutines.withTimeoutOrNull

/** The system gives a receiver ten seconds. */
private const val PATIENCE_MS = 8_000L

class AnswerReceiver : BroadcastReceiver() {
    override fun onReceive(
        context: Context,
        intent: Intent,
    ) {
        val approvalId = intent.getStringExtra(APPROVAL) ?: return
        val answer = intent.getStringExtra(ANSWER) ?: return
        val tag = intent.getStringExtra(TAG) ?: return
        val graph = context.graph
        val pending = goAsync()
        val letGo = graph.hold()
        val taken = CompletableDeferred<Unit>()
        graph.answer(approvalId, answer, tag) { taken.complete(Unit) }
        graph.scope.launch {
            withTimeoutOrNull(PATIENCE_MS) { taken.await() }
            letGo()
            pending.finish()
        }
    }

    companion object {
        const val APPROVAL = "approval"
        const val ANSWER = "answer"
        const val TAG = "tag"
    }
}
