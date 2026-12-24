// One conversation: what was said, what is being done now and the box to say more. A conversation
// not yet begun is its bots and the box.
package anarchy.app.screens

import anarchy.app.MainActivity
import anarchy.app.graph
import anarchy.app.ui.Button
import anarchy.app.ui.Card
import anarchy.app.ui.Header
import anarchy.app.ui.IconButton
import anarchy.app.ui.Look
import anarchy.app.ui.Say
import anarchy.shared.contract.Message
import anarchy.shared.generated.Icons
import anarchy.shared.generated.LetterSizes
import anarchy.shared.look.LocalColors
import anarchy.shared.look.LocalWords
import anarchy.shared.state.TeamState
import anarchy.shared.state.newId
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.LazyListState
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.lazy.rememberLazyListState
import androidx.compose.runtime.Composable
import androidx.compose.runtime.DisposableEffect
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.derivedStateOf
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.testTag
import androidx.compose.ui.unit.dp

@Composable
fun ChatScreen(
    activity: MainActivity,
    state: TeamState,
    way: Way,
    place: Place.Chat,
) {
    val w = LocalWords.current
    val graph = activity.graph
    val id = place.id
    val conversation = id?.let { state.conversations[it] }
    val agentIds = conversation?.agentIds ?: place.agentIds
    val agents = agentIds.map(state::agent)
    val activities = conversation?.activities.orEmpty()
    val working = activities.firstOrNull { it.state == "working" }
    // One still to be begun has its id at once, for a picture taken before the first message.
    val early = rememberSaveable(place) { newId() }
    val target = id ?: early
    val photo = id == null && place.start == "foto"
    val begun =
        when (place.start) {
            "gasto" -> w.app_draftExpense
            "tarefa" -> w.app_draftTask
            "lista" -> w.app_draftList
            else -> ""
        }
    var draft by rememberSaveable(id) { mutableStateOf(if (id == null) begun else "") }
    var after by rememberSaveable(id) { mutableStateOf(false) }
    var attaching by rememberSaveable(id) { mutableStateOf(photo) }
    var listing by rememberSaveable(id) { mutableStateOf(false) }

    // What the server does not give without being asked, and who is looking.
    DisposableEffect(id) {
        if (id != null) {
            graph.tell {
                open(id)
                watching(id)
            }
        }
        onDispose { graph.tell { watching(null) } }
    }

    // A refused message gives its text back to be changed.
    val refused = id?.let { state.refused[it] }
    LaunchedEffect(refused) {
        if (refused != null && draft.isEmpty()) draft = refused.second
    }

    fun send() {
        val text = draft.trim()
        if (text.isEmpty()) return
        draft = ""
        if (id == null) {
            graph.tell { create(agentIds, text, early) }
            way.replace(Place.Chat(early))
        } else {
            val steer = working?.agentId?.takeUnless { after }
            graph.tell { send(id, text, steer) }
        }
    }

    Column(Modifier.fillMaxSize()) {
        val names = agents.joinToString(", ") { it.name }
        val attachments = conversation?.attachments.orEmpty()
        Header(conversation?.title?.ifEmpty { null } ?: names.ifEmpty { w.newConversation }, way::back, under = names) {
            if (attachments.isNotEmpty()) {
                IconButton(Icons.paperclip, "${w.conversationMenu_attachments}, ${attachments.size}", { listing = !listing })
            }
            if (working != null && id != null) {
                Button(w.stopHere, { graph.tell { stop(id, working.agentId) } }, Modifier.testTag("stop"), height = 40.dp)
            }
        }
        Line(state, Modifier.padding(horizontal = 16.dp)) { graph.tell { retryNow() } }
        if (listing) {
            Card(Modifier.padding(horizontal = 16.dp)) {
                attachments.forEach { Say(it.name, lines = 2) }
            }
        }

        val messages = conversation?.messages.orEmpty()
        val list = rememberLazyListState()
        val nearOldest by remember(list) {
            derivedStateOf {
                val last =
                    list.layoutInfo.visibleItemsInfo
                        .lastOrNull()
                        ?.index ?: 0
                last >= list.layoutInfo.totalItemsCount - 2
            }
        }
        LaunchedEffect(nearOldest, messages.firstOrNull()?.id) {
            if (nearOldest && id != null && conversation?.hasOlder == true) graph.tell { loadOlder(id) }
        }
        FollowTheEnd(list, messages)

        // Laid from the end, so that an answer that grows pushes what is above it.
        LazyColumn(
            Modifier.weight(1f).fillMaxWidth().testTag("messages"),
            list,
            reverseLayout = true,
            verticalArrangement = Arrangement.spacedBy(16.dp, Alignment.Top),
            contentPadding = PaddingValues(16.dp),
        ) {
            items(messages.asReversed(), key = { it.id }, contentType = { it.agentId == null }) { message ->
                MessageRow(activity, state, message, queued = message.id in state.queued)
            }
        }

        Column(Modifier.padding(horizontal = 16.dp, vertical = 4.dp), Arrangement.spacedBy(8.dp)) {
            state.sending.filter { it.conversationId == target }.forEach { file ->
                Row(Modifier.fillMaxWidth(), Arrangement.spacedBy(8.dp)) {
                    Say(file.name, Modifier.weight(1f), LetterSizes.s13, LocalColors.current.muted, lines = 1)
                    if (file.failed != null) {
                        Say(w.notDelivered(""), size = LetterSizes.s13, color = LocalColors.current.redInk)
                        IconButton(Icons.x, w.close, { graph.tell { forgetSending(file) } }, size = 32.dp, drawn = 14.dp)
                    }
                }
            }
            refused?.let { Failure(w.notDelivered(w.refusal[it.first] ?: it.first)) }
            activities.forEach { doing -> Pill(state, doing) { graph.tell { if (id != null) stopOrResume(id, doing) } } }
            if (working != null) {
                Row(Modifier.fillMaxWidth(), Arrangement.spacedBy(8.dp)) {
                    Button(w.sayNow, { after = false }, look = if (after) Look.Outline else Look.Strong, height = 40.dp)
                    Button(w.sayAfter, { after = true }, look = if (after) Look.Strong else Look.Outline, height = 40.dp)
                }
            }
            val attaches = id != null || photo
            if (attaching && attaches) {
                AttachMenu(activity, target) { attaching = false }
            }
            val attach = { attaching = !attaching }.takeIf { attaches }
            AskBox(draft, { draft = it }, attach = attach, onSend = ::send)
        }
    }
}

/**
 * Who reads the end stays there as more is said, and one's own message is followed wherever the
 * reading was, even when it comes together with its answer.
 */
@Composable
private fun FollowTheEnd(
    list: LazyListState,
    messages: List<Message>,
) {
    val newest = messages.lastOrNull()?.id
    var last by remember(list) { mutableStateOf<String?>(null) }
    // Before the list is laid out again, when it still says where the reading was.
    DisposableEffect(newest) {
        val said = messages.takeLastWhile { it.id != last }.any { it.agentId == null }
        if (said || !list.canScrollBackward) list.requestScrollToItem(0)
        last = newest
        onDispose {}
    }
}
