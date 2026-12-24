// The bots, the groups, the folders and the other subjects, as the list of conversations of a phone
// (web/src/shell/Contacts.svelte).
package anarchy.app.screens

import anarchy.app.MainActivity
import anarchy.app.graph
import anarchy.app.ui.BotStack
import anarchy.app.ui.Button
import anarchy.app.ui.Count
import anarchy.app.ui.Dots
import anarchy.app.ui.IconButton
import anarchy.app.ui.NameSheet
import anarchy.app.ui.Say
import anarchy.app.ui.Title
import anarchy.app.ui.comingAt
import anarchy.app.ui.lineOf
import anarchy.app.ui.stateInk
import anarchy.app.ui.whenOf
import anarchy.shared.contract.Agent
import anarchy.shared.contract.Commands
import anarchy.shared.contract.ConversationSummary
import anarchy.shared.contract.Folder
import anarchy.shared.contract.FolderCommands
import anarchy.shared.generated.Icons
import anarchy.shared.generated.LetterSizes
import anarchy.shared.look.BotFace
import anarchy.shared.look.Icon
import anarchy.shared.look.LocalColors
import anarchy.shared.look.LocalWords
import anarchy.shared.look.named
import anarchy.shared.state.TeamState
import anarchy.shared.state.inOrder
import anarchy.shared.state.newId
import anarchy.shared.state.stateOf
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.combinedClickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.RowScope
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.platform.testTag
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.semantics.stateDescription
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp

/** What the list shows, in its order. */
private class Contacts(
    val state: TeamState,
) {
    private val order = state.arranged
    private val all = state.workspace?.conversations.orEmpty()
    private val listed = state.bots.filterNot { it.id in order.hidden }

    /** The folders the person keeps a bot of the list in, with their bots. The assistant stays out. */
    val shelves: List<Pair<Folder, List<Agent>>> =
        state.workspace?.folders.orEmpty().mapNotNull { folder ->
            val inside =
                order.shelved
                    .filter { it.folder == folder.id }
                    .map { it.id }
                    .toSet()
            val bots = listed.filter { it.id != state.assistantId && it.id in inside }
            if (bots.isEmpty()) null else folder to bots
        }
    private val shelved = shelves.flatMap { it.second }.toSet()
    val bots = listed.filterNot { it in shelved }
    val hidden = state.bots.filter { it.id in order.hidden }

    /** The conversation touching a bot opens: its latest one alone. */
    val latest: Map<String, ConversationSummary> =
        state.bots.mapNotNull { bot -> all.find { it.agentIds == listOf(bot.id) }?.let { bot.id to it } }.toMap()

    private val loose = all.filter { it.folderId == null }
    val groups = loose.filter { it.agentIds.size > 1 }.inOrder(order.groups) { it.id }
    val folders = state.workspace?.folders.orEmpty()
    val older = loose.filter { it.agentIds.size <= 1 && it !in latest.values }

    fun inside(folder: Folder) = all.filter { it.folderId == folder.id }

    val pinned =
        order.bots
            .filter { it.pinned }
            .map { it.id }
            .toSet() + order.groups
}

@Composable
fun ChatsScreen(
    activity: MainActivity,
    state: TeamState,
    way: Way,
) {
    val w = LocalWords.current
    val colors = LocalColors.current
    val contacts = Contacts(state)
    var menu by remember { mutableStateOf<Movable?>(null) }
    var folderIn by rememberSaveable { mutableStateOf<String?>(null) }
    val choices = activity.graph.choices

    fun line(
        bot: Agent,
        among: List<Agent>,
    ) = Movable("bot", bot.id, bot.name, contacts.latest[bot.id]?.id, among.filter { it.id != state.assistantId }.map { it.id })

    @Composable
    fun bot(
        bot: Agent,
        among: List<Agent>,
    ) {
        val conversation = contacts.latest[bot.id]
        BotContact(
            state,
            bot,
            conversation,
            pinned = bot.id in contacts.pinned,
            options = { menu = line(bot, among) }.takeIf { bot.id != state.assistantId },
        ) { way.go(if (conversation == null) Place.Chat(null, listOf(bot.id)) else Place.Chat(conversation.id)) }
    }

    Column(Modifier.fillMaxWidth()) {
        LazyColumn(
            Modifier.weight(1f).padding(horizontal = 12.dp).testTag("contacts"),
            verticalArrangement = Arrangement.spacedBy(4.dp),
        ) {
            item { Title(w.conversations, Modifier.padding(start = 4.dp, top = 8.dp, bottom = 6.dp)) }
            item { SearchPill { way.go(Place.Search) } }
            item { Line(state) }
            item {
                Heading(w.yourBots) {
                    if (!state.watches) IconButton(Icons.plus, w.createBot, { way.go(Place.NewBot) }, drawn = 16.dp)
                }
            }
            if (state.workspace != null && state.bots.isEmpty()) {
                item { Say(w.app_noBots, Modifier.padding(8.dp), color = colors.muted) }
            }
            items(contacts.bots, key = { "bot-${it.id}" }) { bot(it, contacts.bots) }
            contacts.shelves.forEach { (folder, bots) ->
                val shut = folder.id in choices.shut
                item(key = "shelf-${folder.id}") {
                    ShelfHeading(state, folder, bots, shut) { choices.shut(folder.id, !shut) }
                }
                if (!shut) items(bots, key = { "bot-${it.id}" }) { bot(it, bots) }
            }
            if (contacts.hidden.isNotEmpty()) {
                item(key = "hidden") {
                    KeptAway(w.teamCare_hiddenCount(contacts.hidden.size), contacts.hidden.joinToString(", ") { it.name }) {
                        activity.graph.tell { write(Commands.hide(contacts.hidden.map { it.id }, false)) }
                    }
                }
            }
            item {
                Heading(w.groupsTitle) {
                    val project = state.workspace?.project
                    if (!state.watches && project != null) {
                        IconButton(Icons.folderPlus, w.newFolder, { folderIn = project.id }, drawn = 16.dp)
                    }
                    if (!state.watches) IconButton(Icons.plus, w.newConversation, { way.go(Place.New()) }, drawn = 16.dp)
                }
            }
            items(contacts.groups, key = { it.id }) { group ->
                GroupContact(
                    state,
                    group,
                    pinned = group.id in contacts.pinned,
                    options = { menu = Movable("group", group.id, group.title, group.id, contacts.groups.map { it.id }) },
                ) { way.go(Place.Chat(group.id)) }
            }
            items(contacts.folders, key = { "folder-${it.id}" }) { folder ->
                FolderCard(folder, contacts.inside(folder)) { way.go(Place.Folder(folder.id)) }
            }
            if (contacts.older.isNotEmpty()) {
                item { Heading(w.olderSubjects) {} }
                items(contacts.older, key = { it.id }) { one ->
                    Box(
                        Modifier
                            .fillMaxWidth()
                            .heightIn(min = 48.dp)
                            .clip(RoundedCornerShape(14.dp))
                            .clickable(role = Role.Button) { way.go(Place.Chat(one.id)) }
                            .padding(horizontal = 10.dp),
                        Alignment.CenterStart,
                    ) { Say(one.title, color = colors.muted, lines = 2) }
                }
            }
        }
        Tabs(way, state.workspace?.requests?.size ?: 0)
    }
    menu?.let { ArrangeMenu(activity, state, it) { menu = null } }
    folderIn?.let { project ->
        NameSheet(w.newFolder, "", { folderIn = null }) { name ->
            activity.graph.tell { write(FolderCommands.put(project, newId(), name)) }
        }
    }
}

/** The way into the search, drawn as its field. */
@Composable
private fun SearchPill(onClick: () -> Unit) {
    val colors = LocalColors.current
    Row(
        Modifier
            .fillMaxWidth()
            .heightIn(min = 48.dp)
            .clip(CircleShape)
            .background(colors.panel)
            .border(1.dp, colors.line, CircleShape)
            .clickable(role = Role.Button, onClick = onClick)
            .padding(horizontal = 14.dp),
        Arrangement.spacedBy(10.dp),
        Alignment.CenterVertically,
    ) {
        Icon(Icons.search, colors.muted, size = 17.dp)
        Say(LocalWords.current.openSearch, color = colors.muted)
    }
}

@Composable
private fun Heading(
    title: String,
    action: @Composable () -> Unit,
) {
    Row(Modifier.fillMaxWidth().heightIn(min = 48.dp).padding(start = 10.dp), verticalAlignment = Alignment.CenterVertically) {
        Say(title, Modifier.weight(1f), LetterSizes.s13, LocalColors.current.muted, FontWeight.Medium)
        action()
    }
}

/** A folder over the bots it holds; shut, their faces and how many wait. */
@Composable
private fun ShelfHeading(
    state: TeamState,
    folder: Folder,
    bots: List<Agent>,
    shut: Boolean,
    turn: () -> Unit,
) {
    val colors = LocalColors.current
    val ids = bots.map { it.id }.toSet()
    val waiting =
        state.workspace
            ?.requests
            .orEmpty()
            .count { it.agentId in ids }
    Row(
        Modifier
            .fillMaxWidth()
            .heightIn(min = 48.dp)
            .clip(RoundedCornerShape(14.dp))
            .clickable(role = Role.Button, onClick = turn)
            .padding(horizontal = 4.dp),
        Arrangement.spacedBy(8.dp),
        Alignment.CenterVertically,
    ) {
        Icon(if (shut) Icons.chevronRight else Icons.chevronDown, colors.muted, size = 16.dp)
        Say(folder.name, Modifier.weight(1f), LetterSizes.s13, weight = FontWeight.SemiBold, lines = 1)
        if (shut) {
            BotStack(bots.take(3), 24.dp)
            if (waiting > 0) Count(waiting)
        } else {
            Say(bots.size.toString(), size = LetterSizes.s13, color = colors.muted)
        }
    }
}

/** The bots that are not listed, with the way back. */
@Composable
private fun KeptAway(
    title: String,
    names: String,
    show: () -> Unit,
) {
    val colors = LocalColors.current
    val w = LocalWords.current
    Row(
        Modifier.fillMaxWidth().padding(horizontal = 10.dp, vertical = 6.dp),
        Arrangement.spacedBy(12.dp),
        Alignment.CenterVertically,
    ) {
        Icon(Icons.eye, colors.muted, size = 18.dp)
        Column(Modifier.weight(1f)) {
            Say(title, weight = FontWeight.SemiBold)
            Say(names, size = LetterSizes.s13, color = colors.muted, lines = 2)
        }
        Button(w.teamCare_show, show, Modifier.semantics { contentDescription = "${w.teamCare_show}: $names" }, height = 44.dp)
    }
}

/** A folder of conversations, before the loose ones. */
@Composable
private fun FolderCard(
    folder: Folder,
    inside: List<ConversationSummary>,
    open: () -> Unit,
) {
    val colors = LocalColors.current
    val w = LocalWords.current
    val shape = RoundedCornerShape(22.dp)
    val waits = inside.any { it.waiting > 0 }
    Row(
        Modifier
            .fillMaxWidth()
            .padding(top = 4.dp)
            .heightIn(min = 64.dp)
            .clip(shape)
            .background(colors.panel)
            .border(1.dp, colors.line, shape)
            .clickable(role = Role.Button, onClick = open)
            .semantics { if (waits) stateDescription = w.waitingForYou }
            .padding(horizontal = 14.dp),
        Arrangement.spacedBy(12.dp),
        Alignment.CenterVertically,
    ) {
        Icon(Icons.folder, colors.muted, size = 36.dp)
        Say(folder.name, Modifier.weight(1f), weight = FontWeight.SemiBold, lines = 1)
        if (waits) Box(Modifier.size(8.dp).background(colors.orange, CircleShape))
        Say(inside.size.toString(), size = LetterSizes.s13, color = colors.muted)
        Icon(Icons.chevronRight, colors.muted, size = 18.dp)
    }
}

/** One bot or one group, as a person in a chat. A long press opens what can be done with the line. */
@Composable
private fun ContactRow(
    name: String,
    at: String,
    answering: Boolean,
    pinned: Boolean,
    unread: Boolean,
    options: (() -> Unit)?,
    open: () -> Unit,
    lead: @Composable () -> Unit,
    line: @Composable RowScope.() -> Unit,
) {
    val colors = LocalColors.current
    val w = LocalWords.current
    Row(
        Modifier
            .fillMaxWidth()
            .heightIn(min = 62.dp)
            .clip(RoundedCornerShape(20.dp))
            .combinedClickable(
                role = Role.Button,
                onLongClickLabel = options?.let { w.arrange_more(name) },
                onLongClick = options,
                onClick = open,
            ).padding(horizontal = 10.dp, vertical = 6.dp),
        Arrangement.spacedBy(12.dp),
        Alignment.CenterVertically,
    ) {
        Box(Modifier.size(44.dp)) { lead() }
        Column(Modifier.weight(1f)) {
            Row(Modifier.fillMaxWidth(), Arrangement.spacedBy(8.dp), Alignment.CenterVertically) {
                Say(name, Modifier.weight(1f), weight = FontWeight.SemiBold, lines = 1)
                if (pinned) Icon(Icons.pin, colors.muted, Modifier.semantics { contentDescription = w.adjust_pinned }, 13.dp)
                if (answering) {
                    Dots(colors.greenInk)
                } else if (at.isNotEmpty()) {
                    Say(at, size = LetterSizes.s12, color = colors.muted)
                }
                if (unread) Box(Modifier.size(10.dp).background(colors.orange, CircleShape).semantics { contentDescription = w.unread })
            }
            Row(Modifier.fillMaxWidth(), Arrangement.spacedBy(6.dp), Alignment.CenterVertically, content = line)
        }
    }
}

@Composable
private fun BotContact(
    state: TeamState,
    bot: Agent,
    conversation: ConversationSummary?,
    pinned: Boolean,
    options: (() -> Unit)?,
    open: () -> Unit,
) {
    val w = LocalWords.current
    val colors = LocalColors.current
    val now = System.currentTimeMillis()
    val doing = state.stateOf(bot.id, now)
    val waiting =
        state.workspace
            ?.requests
            .orEmpty()
            .filter { it.agentId == bot.id }
    val pause = bot.pausedUntil?.takeIf { waiting.isEmpty() && it > now }
    val idle = if (doing == "listening" && bot.id == state.assistantId) w.askMe else conversation?.title
    val line =
        if (pause != null) {
            w.pill_pausedLine(comingAt(pause))
        } else {
            state.lineOf(w, bot.id, doing, idle) ?: bot.role.ifEmpty { w.botState[doing].orEmpty() }
        }
    ContactRow(
        bot.name,
        whenOf(waiting.firstOrNull()?.at ?: bot.freeSince ?: 0),
        answering =
            state.workspace
                ?.live
                .orEmpty()
                .any { it.activity.agentId == bot.id && it.activity.state == "working" },
        pinned,
        unread = conversation?.id in state.arranged.unread,
        options,
        open,
        lead = { BotFace(bot.shape, colors.named(bot.color), size = 44.dp, state = doing) },
    ) {
        Say(line, Modifier.weight(1f), LetterSizes.s13, colors.stateInk(doing), lines = 1)
        if (waiting.isNotEmpty()) Count(waiting.size)
    }
}

@Composable
private fun GroupContact(
    state: TeamState,
    group: ConversationSummary,
    pinned: Boolean,
    options: () -> Unit,
    open: () -> Unit,
) {
    val w = LocalWords.current
    val colors = LocalColors.current
    val asking = state.workspace?.requests?.find { it.conversationId == group.id }
    val agents = group.agentIds.map(state::agent)
    val line =
        if (asking != null) {
            "${state.agent(asking.agentId).name} ${w.waitingForYou}"
        } else {
            agents.joinToString(", ") { it.name }
        }
    ContactRow(
        group.title,
        "",
        answering =
            state.workspace
                ?.live
                .orEmpty()
                .any { it.conversationId == group.id && it.activity.state == "working" },
        pinned,
        unread = group.id in state.arranged.unread,
        options,
        open,
        lead = {
            Box(Modifier.size(44.dp)) {
                agents.take(2).forEachIndexed { at, agent ->
                    BotFace(
                        agent.shape,
                        colors.named(agent.color),
                        Modifier.align(if (at == 0) Alignment.TopStart else Alignment.BottomEnd),
                        30.dp,
                    )
                }
            }
        },
    ) {
        Say(line, Modifier.weight(1f), LetterSizes.s13, if (asking != null) colors.orangeInk else colors.muted, lines = 1)
        if (group.waiting > 0) Count(group.waiting)
    }
}

/** A conversation in a list of a phone, as web/src/folders/ConversationCard.svelte. */
@Composable
fun ConversationCard(
    state: TeamState,
    conversation: ConversationSummary,
    open: () -> Unit,
) {
    val colors = LocalColors.current
    val w = LocalWords.current
    val shape = RoundedCornerShape(22.dp)
    Row(
        Modifier
            .fillMaxWidth()
            .heightIn(min = 76.dp)
            .clip(shape)
            .background(colors.panel)
            .border(1.dp, colors.line, shape)
            .clickable(role = Role.Button, onClick = open)
            .padding(horizontal = 14.dp, vertical = 8.dp),
        Arrangement.spacedBy(12.dp),
        Alignment.CenterVertically,
    ) {
        BotStack(conversation.agentIds.map(state::agent), 34.dp)
        Column(Modifier.weight(1f)) {
            Say(conversation.title, weight = FontWeight.SemiBold, lines = 1)
            Say(conversation.latest, size = LetterSizes.s13, color = colors.muted, lines = 1)
        }
        if (conversation.waiting > 0) {
            Count(conversation.waiting, Modifier.semantics { contentDescription = "${conversation.waiting} ${w.waitingForYou}" })
        }
    }
}
