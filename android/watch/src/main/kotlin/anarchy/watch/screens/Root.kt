// Which screen is on, coming in first, and what every screen reads.
package anarchy.watch.screens

import anarchy.shared.link.LinkState
import anarchy.shared.state.Session
import anarchy.shared.state.TeamState
import anarchy.watch.MainActivity
import anarchy.watch.Page
import anarchy.watch.glance.Glances
import anarchy.watch.graph
import anarchy.watch.notify.Notices
import anarchy.watch.ui.Black
import androidx.activity.compose.BackHandler
import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.collectAsState
import androidx.compose.runtime.getValue
import androidx.compose.runtime.key
import androidx.compose.ui.Modifier
import androidx.wear.compose.foundation.BasicSwipeToDismissBox

/** What a screen has in its hands: the pages, the session and what it knows. */
class Here(
    val activity: MainActivity,
    val session: Session,
    val state: TeamState,
) {
    val pages get() = activity.pages
    val graph get() = activity.graph

    fun open(page: Page) = pages.open(page)

    fun back() = pages.back()
}

@Composable
fun Root(activity: MainActivity) {
    val session = activity.graph.session
    if (session == null) {
        Entrance(activity)
        return
    }
    val state by session.state.collectAsState()
    val here = Here(activity, session, state)
    val pages = activity.pages
    val requests = state.workspace?.requests
    LaunchedEffect(requests) {
        requests?.let { now -> Glances.waiting(activity, now.map { it.conversationId }.toSet()) }
    }
    // Left by the swipe or the button of the system, the call is over.
    val calling = pages.calling
    LaunchedEffect(calling) { if (!calling) activity.graph.live?.hangUp() }
    // The server took this watch out of the devices: there is nothing of it to keep.
    LaunchedEffect(state.link) { if (state.link == LinkState.SignedOut) activity.graph.leave() }
    // Out of step with the server, there is nothing else to do with this watch.
    when (state.link) {
        LinkState.AppTooOld -> return WatchOld()
        is LinkState.ServerTooOld -> return ServerOld()
        else -> Unit
    }
    // Who rings takes the screen until the person says, as long as the server rings.
    val ringing = state.phone.ringing?.takeIf { it.id != activity.graph.dismissed && activity.graph.live == null }
    LaunchedEffect(state.phone.ringing == null) { if (state.phone.ringing == null) Notices.rang(activity) }
    if (ringing != null) {
        key(ringing.id) { here.Ringing(ringing) }
        return
    }
    BackHandler(pages.depth > 1) { pages.back() }
    BasicSwipeToDismissBox(
        onDismissed = pages::back,
        backgroundKey = pages.under ?: Page.Home,
        contentKey = pages.top,
        userSwipeEnabled = pages.depth > 1,
    ) { background ->
        val page = if (background) pages.under else pages.top
        Box(Modifier.fillMaxSize().background(Black)) {
            key(page) { page?.let { here.Show(it) } }
        }
    }
}

@Composable
private fun Here.Show(page: Page) {
    when (page) {
        Page.Home -> Home()
        Page.Today -> Today()
        Page.More -> More()
        is Page.Talk -> Talk(page)
        is Page.Answer -> Answer(page)
        is Page.Request -> RequestScreen(page.approvalId)
        is Page.Phone -> OnPhone(page.why, page.place)
        is Page.Working -> Working(page)
        is Page.Thing -> Thing(page.id)
        Page.Tasks -> Tasks()
        Page.Shopping -> Shopping()
        Page.Board -> Board()
        Page.Routines -> Routines()
        Page.Automations -> Automations()
        Page.Mail -> Mail()
        is Page.Draft -> Draft(page.id)
        Page.Usage -> Usage()
        Page.Pause -> Pause()
        Page.Server -> ServerCare()
        Page.Health -> Health()
        Page.Morning -> Morning()
        Page.Mission -> Mission()
        Page.Calls -> Calls()
        is Page.Call -> CallScreen(page.conversationId)
        is Page.Team -> Team(page.conversationId)
        is Page.Decide -> Decide(page)
        Page.Record -> Record()
        Page.Note -> Note()
    }
}
