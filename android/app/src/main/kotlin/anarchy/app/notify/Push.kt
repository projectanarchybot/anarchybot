// What arrives through the deliverer of the phone (UnifiedPush). The server encrypts it for this
// app, so the deliverer reads nothing of it.
package anarchy.app.notify

import anarchy.app.Graph
import anarchy.app.graph
import anarchy.app.widgets.Looks
import anarchy.shared.contract.Wire
import anarchy.shared.state.Session
import android.app.Activity
import android.content.Context
import kotlinx.coroutines.CompletableDeferred
import kotlinx.coroutines.delay
import kotlinx.coroutines.flow.first
import kotlinx.coroutines.launch
import kotlinx.coroutines.withTimeoutOrNull
import kotlinx.serialization.Serializable
import org.unifiedpush.android.connector.FailedReason
import org.unifiedpush.android.connector.PushService
import org.unifiedpush.android.connector.UnifiedPush
import org.unifiedpush.android.connector.data.PushEndpoint
import org.unifiedpush.android.connector.data.PushMessage

private const val PATIENCE_MS = 8_000L

/** The tag of a message that only wakes the app, to hear what is asked of the phone (crates/core/src/notices). */
private const val PHONE = "phone"

/** The tag the server puts on the notice of a call (crates/core/src/calls). */
private const val CALLING = "calling"

@Serializable
private data class Told(
    val title: String,
    val body: String = "",
    val tag: String,
    val url: String = "#/",
    /** Changes what is up without a sound. */
    val quiet: Boolean = false,
    /** The tags of what no longer waits, to be taken down. */
    val close: List<String> = emptyList(),
)

object Deliverer {
    /** The app that delivers on this phone, by the name the person knows it by. */
    fun name(context: Context): String? {
        val distributor =
            UnifiedPush.getAckDistributor(context) ?: UnifiedPush.getDistributors(context).firstOrNull() ?: return null
        val packages = context.packageManager
        return runCatching { packages.getApplicationLabel(packages.getApplicationInfo(distributor, 0)).toString() }
            .getOrDefault(distributor)
    }

    fun register(activity: Activity) {
        UnifiedPush.tryUseCurrentOrDefaultDistributor(activity) { chosen ->
            if (!chosen) {
                val first = UnifiedPush.getDistributors(activity).firstOrNull() ?: return@tryUseCurrentOrDefaultDistributor
                UnifiedPush.saveDistributor(activity, first)
            }
            val context = activity.applicationContext
            context.graph.tell {
                pushKey { key ->
                    try {
                        UnifiedPush.register(context, vapid = key)
                    } catch (_: UnifiedPush.VapidNotValidException) {
                        // The notices are left to the open link.
                    }
                }
            }
        }
    }

    fun unregister(context: Context) {
        context.graph.tell { unsubscribe() }
        UnifiedPush.unregister(context)
    }
}

/** Bound only by the library, inside the app. */
class Push : PushService() {
    override fun onNewEndpoint(
        endpoint: PushEndpoint,
        instance: String,
    ) {
        val keys = endpoint.pubKeySet ?: return
        val graph = graph
        if (!graph.choices.notices) return
        // The link stays until the server has answered, or for as long as a service may take.
        val letGo = graph.hold()
        val answered = CompletableDeferred<Unit>()
        graph.tell { subscribe(endpoint.url, keys.pubKey, keys.auth, graph.spoken()) { answered.complete(Unit) } }
        graph.scope.launch {
            withTimeoutOrNull(PATIENCE_MS) { answered.await() }
            letGo()
        }
    }

    override fun onMessage(
        message: PushMessage,
        instance: String,
    ) {
        if (!message.decrypted) return
        val told =
            runCatching { Wire.decodeFromString(Told.serializer(), message.content.decodeToString()) }.getOrNull() ?: return
        val graph = graph
        val session = graph.session ?: return
        val context = applicationContext
        if (told.tag == PHONE) return listen(graph)
        told.close.forEach { Notices.answered(context, it) }
        // Nothing takes its place.
        if (told.tag in told.close) return Looks.soon(context)
        val notice = Notice(told.tag, told.title, told.body, told.url, quiet = told.quiet)
        if (told.tag == CALLING) return waitForTheRing(graph, session, notice)
        Notices.show(context, graph.words(), notice)
        // The message does not say what is asked, so the server does, and the notice gains its buttons.
        val conversationId = notice.conversationId
        // Something happened: what the widgets show is read again, and a work told of is over.
        Looks.soon(context)
        if (conversationId == null) return
        Working.cancel(context, conversationId)
        // What was kept on the device may still list a request answered since.
        val kept = session.state.value.workspace
        val letGo = graph.hold()
        graph.scope.launch {
            val request =
                withTimeoutOrNull(PATIENCE_MS) { session.state.first { it.workspace !== kept } }
                    ?.workspace
                    ?.requests
                    ?.find { it.conversationId == conversationId }
            if (request != null) {
                val name =
                    session.state.value
                        .agent(request.agentId)
                        .name
                val words = graph.words()
                Notices.show(context, words, noticeOf(request, name, words).with(quiet = notice.quiet))
            }
            letGo()
        }
    }

    /** The link is held for what the server asks as it opens: an alarm to set, list or take away. */
    private fun listen(graph: Graph) {
        val letGo = graph.hold()
        graph.scope.launch {
            delay(PATIENCE_MS)
            letGo()
        }
    }

    /** A bot calls: the link is opened so that it rings as a call. One no longer ringing is only told. */
    private fun waitForTheRing(
        graph: Graph,
        session: Session,
        notice: Notice,
    ) {
        val context = applicationContext
        val letGo = graph.hold()
        graph.scope.launch {
            val rings = withTimeoutOrNull(PATIENCE_MS) { session.state.first { it.phone.ringing != null } }
            if (rings == null || !Notices.allowed(context)) Notices.show(context, graph.words(), notice)
            letGo()
        }
    }

    override fun onRegistrationFailed(
        reason: FailedReason,
        instance: String,
    ) = Unit

    override fun onUnregistered(instance: String) = Unit
}
