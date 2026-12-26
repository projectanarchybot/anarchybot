// What a touch on the notice of a proof opens: the browser of the bot, while somebody is still
// wanted there, and else the conversation.
package anarchy.app.screens

import anarchy.app.Graph
import anarchy.shared.contract.Commands
import anarchy.shared.link.LinkState
import anarchy.shared.link.UNANSWERED
import anarchy.shared.state.Session
import kotlinx.coroutines.CompletableDeferred
import kotlinx.coroutines.flow.first
import kotlinx.coroutines.withTimeoutOrNull

/** How long the server is waited for before what was kept on the device is gone by. */
private const val PATIENCE_MS = 4_000L

/** Whether the browser of a bot waits for the person in this conversation. */
private fun Session.wantsTheBrowser(conversationId: String) =
    state.value.workspace
        ?.requests
        ?.any { it.conversationId == conversationId && it.approval.kind == "handover" } == true

/**
 * Takes the way to the browser over where the person was, or over the conversation when the app
 * comes from nothing (`cold`). False when it could not be told yet and is to be tried once the
 * person is in.
 */
internal suspend fun showBrowser(
    graph: Graph,
    session: Session,
    way: Way,
    conversationId: String,
    cold: Boolean,
): Boolean {
    val browser = Place.Browser(conversationId)
    if (way.here == browser) return true
    if (way.here is Place.Browser) way.back()

    fun conversation() {
        val known =
            session.state.value.workspace
                ?.conversations
                ?.any { it.id == conversationId } == true
        if (known) way.go(Place.Chat(conversationId))
    }
    // Shown at once when the list kept here says so, and the server is asked all the same: that
    // list may be old, and what it asked over.
    val listed = session.wantsTheBrowser(conversationId)
    if (cold) conversation()
    if (listed) way.go(browser)
    val answered = CompletableDeferred<Boolean>()
    graph.tell { askOnce(Commands.home()) { answered.complete(it.reason != UNANSWERED) } }
    if (withTimeoutOrNull(PATIENCE_MS) { answered.await() } != true) {
        val link = withTimeoutOrNull(PATIENCE_MS) { session.state.first { it.link != LinkState.Connecting } }?.link
        if (link == LinkState.SignedOut) return false
        if (!listed) conversation()
        return true
    }
    if (session.wantsTheBrowser(conversationId)) {
        way.go(browser)
    } else {
        if (way.here == browser) way.back()
        conversation()
    }
    return true
}
