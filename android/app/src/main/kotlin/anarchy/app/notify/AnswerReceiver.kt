// What is done from a notice: "Autorizar" and "Recusar" touched on it, and from the car what was
// said back and that it was read.
package anarchy.app.notify

import anarchy.app.Graph
import anarchy.app.graph
import anarchy.shared.state.Session
import android.app.KeyguardManager
import android.content.BroadcastReceiver
import android.content.Context
import android.content.Intent
import androidx.core.app.RemoteInput
import kotlinx.coroutines.CompletableDeferred
import kotlinx.coroutines.flow.first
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
        if (intent.action == HANG_UP) {
            context.graph.carCall?.hangUp()
            return
        }
        val tag = intent.getStringExtra(TAG) ?: return
        val graph = context.graph
        val session = graph.session ?: return
        val notice =
            Notice(
                tag = tag,
                title = intent.getStringExtra(TITLE).orEmpty(),
                body = intent.getStringExtra(BODY).orEmpty(),
                place = intent.getStringExtra(PLACE) ?: "#/",
                approvalId = intent.getStringExtra(APPROVAL),
            )
        if (intent.action == READ) {
            Notices.cancel(context, tag)
            val conversationId = notice.conversationId ?: return
            hold(graph) { session.markRead(conversationId) }
            return
        }
        // Older systems do not ask for the unlock by themselves: the notice stays and nothing is said. The car
        // is used with the phone locked, and is the person's.
        val locked = context.getSystemService(KeyguardManager::class.java).isDeviceLocked
        if (locked && !graph.driving()) return

        if (intent.action == REPLY) {
            val said = RemoteInput.getResultsFromIntent(intent)?.getCharSequence(SAID)?.toString()
            if (!said.isNullOrBlank()) hold(graph) { reply(context, graph, session, notice, said) }
            return
        }
        val answer = intent.getStringExtra(ANSWER)?.takeIf { it == "once" || it == "refuse" } ?: return
        val approvalId = notice.approvalId ?: return
        hold(graph) { touched(context, graph, session, notice, approvalId, answer) }
    }

    /** Keeps the link open and the receiver alive while `deed` waits for the server. */
    private fun hold(
        graph: Graph,
        deed: suspend () -> Unit,
    ) {
        val letGo = graph.hold()
        val done = goAsync()
        graph.scope.launch {
            deed()
            letGo()
            done.finish()
        }
    }

    private suspend fun touched(
        context: Context,
        graph: Graph,
        session: Session,
        notice: Notice,
        approvalId: String,
        answer: String,
    ) {
        val reply = CompletableDeferred<String?>()
        session.answer(approvalId, answer, done = reply::complete)
        val failed = withTimeoutOrNull(PATIENCE_MS) { reply.await() ?: "" }
        if (failed == "") {
            Notices.cancel(context, notice.tag)
        } else {
            // Not taken, or no answer in time: the app says how it stands.
            val words = graph.words()
            val why = failed?.let { words.refusal[it] } ?: words.unreachable
            Notices.show(context, words, Notice(notice.tag, words.app_openNotice, why, notice.place))
        }
    }

    /** A yes or a no to a request, judged by the server; anything else is said to the bot. */
    private suspend fun reply(
        context: Context,
        graph: Graph,
        session: Session,
        notice: Notice,
        said: String,
    ) {
        val words = graph.words()
        val approvalId = notice.approvalId
        if (approvalId != null) {
            val became = CompletableDeferred<String?>()
            session.answerSaid(approvalId, said, graph.spoken(), became::complete)
            // Said back, so that who drives knows what was understood.
            val answered = withTimeoutOrNull(PATIENCE_MS) { became.await() }
            val back = "${words.app_understood(said)} ${saidOutcome(words, answered)}"
            // What was not answered can still be, by voice or by the buttons.
            val still = approvalId.takeIf { answered != "allowed" && answered != "refused" }
            Notices.show(context, words, notice.with(body = back, approvalId = still, replied = said))
            return
        }
        val conversationId = notice.conversationId
        if (conversationId != null) {
            session.send(conversationId, said, driving = graph.driving())
        } else {
            val assistant = session.state.value.assistantId ?: return
            session.create(listOf(assistant), said, driving = graph.driving())
        }
        // The car waits for the notice to show what was said.
        Notices.show(context, words, notice.with(replied = said, quiet = true))
        withTimeoutOrNull(PATIENCE_MS) { session.state.first { it.queued.isEmpty() } }
    }

    companion object {
        const val REPLY = "anarchy.app.REPLY"
        const val READ = "anarchy.app.READ"
        const val HANG_UP = "anarchy.app.HANG_UP"
        const val SAID = "said"
        const val APPROVAL = "approval"
        const val ANSWER = "answer"
        const val TAG = "tag"
        const val TITLE = "title"
        const val BODY = "body"
        const val PLACE = "place"
    }
}
