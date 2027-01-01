// One conversation: what was said, what is being done now and the box to say more. A conversation
// not yet begun is its bots and the box.
package anarchy.app.screens

import anarchy.app.MainActivity
import anarchy.app.call.From
import anarchy.app.graph
import anarchy.app.ui.Button
import anarchy.app.ui.Card
import anarchy.app.ui.Header
import anarchy.app.ui.IconButton
import anarchy.app.ui.Look
import anarchy.app.ui.Say
import anarchy.app.ui.Strip
import anarchy.shared.contract.FolderCommands
import anarchy.shared.contract.Message
import anarchy.shared.contract.PageCommands
import anarchy.shared.contract.Quote
import anarchy.shared.generated.Icons
import anarchy.shared.generated.LetterSizes
import anarchy.shared.look.LocalColors
import anarchy.shared.look.LocalWords
import anarchy.shared.look.pageWords
import anarchy.shared.state.TeamState
import anarchy.shared.state.greetedIn
import anarchy.shared.state.newId
import anarchy.shared.state.rows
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
import anarchy.shared.state.Card as Held
import anarchy.shared.state.Row as Told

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
    val photo = id == null && (place.start == "foto" || place.start == "recibo")
    val begun =
        when (place.start) {
            "gasto" -> w.app_draftExpense
            "recibo" -> pageWords().things_photoRequest
            "tarefa" -> w.app_draftTask
            "lista" -> w.app_draftList
            "semana" -> w.offering_changeAsk
            else -> ""
        }
    var draft by rememberSaveable(id) { mutableStateOf(if (id == null) begun.ifEmpty { place.asking } else "") }
    // What the message being written is about, and what the last one sent was, should it be refused.
    var quoting by rememberSaveable(id, stateSaver = QuotesSaver) { mutableStateOf(emptyList<Quote>()) }
    var quoted by remember(id) { mutableStateOf(emptyList<Quote>()) }
    var after by rememberSaveable(id) { mutableStateOf(false) }
    var attaching by rememberSaveable(id) { mutableStateOf(photo) }
    var listing by rememberSaveable(id) { mutableStateOf(false) }
    // The cards of calls and meetings whose words are shown.
    var opened by rememberSaveable(id) { mutableStateOf(emptyList<String>()) }
    val call = rememberCaller(activity) { way.go(Place.Call(it)) }
    val going = conversation?.meetings?.find { it.state == "going" }
    var keeping by rememberSaveable { mutableStateOf(false) }

    // What the server does not give without being asked, and who is looking.
    DisposableEffect(id) {
        // The sound stops with the conversation.
        val player = graph.player
        if (id != null) {
            graph.tell {
                open(id)
                watching(id)
            }
        }
        onDispose {
            player.stop()
            graph.tell { watching(null) }
        }
    }

    // A refused message gives its text back to be changed.
    val refused = id?.let { state.refused[it] }
    LaunchedEffect(refused) {
        if (refused != null && draft.isEmpty()) {
            draft = refused.second
            quoting = quoted
        }
    }

    /** The quotes go with what is sent, and leave the field. */
    fun takeQuoting() =
        quoting.also {
            quoted = it
            quoting = emptyList()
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
            val about = takeQuoting()
            graph.tell { send(id, text, steer, quotes = about) }
        }
    }

    // What was said aloud is kept already, and goes as a message of its words.
    fun said(
        conversationId: String,
        messageId: String,
        text: String,
    ) {
        if (id == null) {
            graph.tell { create(agentIds, text, conversationId, id = messageId) }
            way.replace(Place.Chat(conversationId))
        } else {
            val steer = working?.agentId?.takeUnless { after }
            val about = takeQuoting()
            graph.tell { send(conversationId, text, steer, messageId, quotes = about) }
        }
    }

    Column(Modifier.fillMaxSize()) {
        val names = agents.joinToString(", ") { it.name }
        val attachments = conversation?.attachments.orEmpty()
        // The one bot of a conversation is opened from its title, as the web opens it from there.
        val itsBot = agents.singleOrNull()?.let { one -> { way.go(Place.Page("agentes", one.id)) } }
        val title = conversation?.title?.ifEmpty { null } ?: names.ifEmpty { w.newConversation }
        Header(title, way::back, under = names, open = itsBot) {
            if (id != null && !state.watches) {
                val calls = state.workspace?.calls == true
                when {
                    agentIds.size == 1 -> {
                        if (calls) IconButton(Icons.phone, w.call_phone, { call(id, agentIds.first(), From.New) })
                    }

                    agentIds.size > 1 && going == null -> {
                        IconButton(Icons.phone, w.meetings_start, { way.go(Place.Meeting(id)) })
                    }

                    going != null && calls && graph.call == null -> {
                        IconButton(Icons.phone, w.meetings_join, { call(id, going.chair, From.New) })
                    }
                }
            }
            if (attachments.isNotEmpty()) {
                IconButton(Icons.paperclip, "${w.conversationMenu_attachments}, ${attachments.size}", { listing = !listing })
            }
            if (state.participates && id != null && !state.workspace?.folders.isNullOrEmpty()) {
                IconButton(Icons.ellipsis, w.conversationMenu_more, { keeping = true })
            }
            val run = state.workspace?.runs?.find { it.conversationId == id && it.state == "running" }
            if (run != null && state.participates) {
                Button(
                    w.stopHere,
                    { graph.tell { askOnce(PageCommands.stopFlow(run.id)) {} } },
                    Modifier.testTag("stopFlow"),
                    height = 40.dp,
                )
            } else if (working != null && id != null) {
                Button(w.stopHere, { graph.tell { stop(id, working.agentId) } }, Modifier.testTag("stop"), height = 40.dp)
            }
        }
        if (keeping && id != null) {
            val current =
                state.workspace
                    ?.conversations
                    ?.find { it.id == id }
                    ?.folderId
            KeepIn(state, current, { keeping = false }) { graph.tell { write(FolderCommands.move(id, it)) } }
        }
        Line(state, Modifier.padding(horizontal = 16.dp)) { graph.tell { retryNow() } }
        going?.let { MeetingStrip(activity, state, it) }
        if (listing) {
            Card(Modifier.padding(horizontal = 16.dp)) {
                attachments.forEach { Say(it.name, lines = 2) }
            }
        }

        val messages = conversation?.messages.orEmpty()
        val rows = conversation?.rows(opened.toSet()).orEmpty()
        val recordings = attachments.mapNotNull { file -> file.saidIn?.let { it to file } }.toMap()
        // The answers to what was asked aloud show their button to be heard.
        val answeringAloud =
            remember(messages, attachments) {
                var aloud = false
                messages
                    .filter { one ->
                        if (one.agentId == null) aloud = one.id in recordings
                        one.agentId != null && aloud
                    }.map { it.id }
                    .toSet()
            }

        fun toggle(card: String) {
            opened = if (card in opened) opened - card else opened + card
        }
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

        // What the search found is shown, loading what came before it until it is there.
        var sought by rememberSaveable(id) { mutableStateOf(place.seek) }
        LaunchedEffect(sought, messages.firstOrNull()?.id, messages.size) {
            val wanted = sought ?: return@LaunchedEffect
            val at = messages.asReversed().indexOfFirst { it.id == wanted }
            if (at >= 0) {
                list.scrollToItem(at)
                sought = null
            } else if (id != null && conversation?.hasOlder == true) {
                graph.tell { loadOlder(id) }
            }
        }

        state.workspace?.runs?.filter { it.conversationId == id && it.state == "running" }?.forEach { run ->
            Strip(state, run, Modifier.padding(horizontal = 16.dp))
        }

        // Laid from the end, so that an answer that grows pushes what is above it.
        LazyColumn(
            Modifier.weight(1f).fillMaxWidth().testTag("messages"),
            list,
            reverseLayout = true,
            verticalArrangement = Arrangement.spacedBy(16.dp, Alignment.Bottom),
            contentPadding = PaddingValues(16.dp),
        ) {
            items(
                rows.asReversed(),
                key = {
                    when (it) {
                        is Told.Said -> it.message.id
                        is Told.Stood -> it.card.id
                    }
                },
                contentType = { (it as? Told.Said)?.message?.agentId == null },
            ) { row ->
                when (row) {
                    is Told.Said -> {
                        val message = row.message
                        // One column: in a list laid from the end, two pieces of one item would come out turned over.
                        Column(verticalArrangement = Arrangement.spacedBy(12.dp)) {
                            MessageRow(
                                activity,
                                state,
                                id.orEmpty(),
                                message,
                                queued = message.id in state.queued,
                                recording = recordings[message.id],
                                spoken = message.id in answeringAloud,
                                onReply =
                                    { quoting = quoting.replyingTo(message) }
                                        .takeIf {
                                            id != null && state.participates && !message.open && message.text.isNotEmpty()
                                        },
                            )
                            conversation?.serviceOffers?.filter { it.messageId == message.id }?.forEach {
                                ServiceOfferCard(activity, state, id.orEmpty(), it)
                            }
                        }
                    }

                    is Told.Stood -> {
                        val card = row.card
                        val open = card.id in opened
                        when (card) {
                            is Held.OfCall -> CallCard(card.call, open) { toggle(card.id) }
                            is Held.OfMeeting -> RecordCard(activity, state, card.meeting, open) { toggle(card.id) }
                        }
                    }
                }
            }
        }

        Column(Modifier.padding(horizontal = 16.dp, vertical = 4.dp), Arrangement.spacedBy(8.dp)) {
            state.sending.filter { it.conversationId == target }.forEach { file ->
                Row(Modifier.fillMaxWidth(), Arrangement.spacedBy(8.dp)) {
                    Say(file.name, Modifier.weight(1f), LetterSizes.s13, LocalColors.current.muted, lines = 1)
                    if (file.failed != null) {
                        Say(w.unsent_said(""), size = LetterSizes.s13, color = LocalColors.current.redInk)
                        IconButton(Icons.x, w.close, { graph.tell { forgetSending(file) } }, size = 32.dp, drawn = 14.dp)
                    }
                }
            }
            OnCall(activity, state, way)
            refused?.let { Failure(w.unsent_said(w.refusal[it.first] ?: it.first)) }
            if (state.participates && state.workspace?.botsPaused == true) PausedNotice(activity, state)
            activities.forEach { doing -> Pill(state, doing) { graph.tell { if (id != null) stopOrResume(id, doing) } } }
            val greeted = greetedIn(messages)
            if (greeted != null && id != null && state.participates && working == null && draft.isEmpty()) {
                Usual(activity, id, greeted) { text -> graph.tell { send(id, text, null) } }
            }
            if (working != null) {
                Row(Modifier.fillMaxWidth(), Arrangement.spacedBy(8.dp)) {
                    Button(w.sayNow, { after = false }, look = if (after) Look.Outline else Look.Strong, height = 40.dp)
                    Button(w.sayAfter, { after = true }, look = if (after) Look.Strong else Look.Outline, height = 40.dp)
                }
            }
            Quotes(quoting) { quoting = quoting - it }
            val attaches = id != null || photo
            if (attaching && attaches) {
                AttachMenu(activity, { files -> graph.tell { attach(target, files) } }) { attaching = false }
            }
            Talk(activity, state, id ?: early.takeIf { photo }, { draft = dictated(draft, it) }, ::said) { mic ->
                val plus = (w.attach to { attaching = !attaching }).takeIf { attaches }
                AskBox(draft, { draft = it }, plus = plus, mic = mic, onSend = ::send)
            }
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
