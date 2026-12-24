// The bots, the groups and the other subjects, as the list of conversations of a phone.
package anarchy.app.screens

import anarchy.app.MainActivity
import anarchy.app.ui.Count
import anarchy.app.ui.Field
import anarchy.app.ui.IconButton
import anarchy.app.ui.Say
import anarchy.app.ui.Title
import anarchy.app.ui.doing
import anarchy.app.ui.request
import anarchy.app.ui.whenOf
import anarchy.shared.contract.Agent
import anarchy.shared.contract.ConversationSummary
import anarchy.shared.generated.Icons
import anarchy.shared.generated.LetterSizes
import anarchy.shared.look.BotFace
import anarchy.shared.look.LocalColors
import anarchy.shared.look.LocalWords
import anarchy.shared.look.named
import anarchy.shared.state.TeamState
import anarchy.shared.state.stateOf
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp

private class Contacts(
    val bots: List<Agent>,
    val latest: Map<String, ConversationSummary>,
    val groups: List<ConversationSummary>,
    val older: List<ConversationSummary>,
)

/** A bot opens its latest subject alone; what that does not open is under "Outros assuntos". */
private fun contactsOf(
    state: TeamState,
    search: String,
): Contacts {
    val all = state.workspace?.conversations.orEmpty()
    val latest =
        state.bots
            .mapNotNull { bot -> all.find { it.agentIds == listOf(bot.id) }?.let { bot.id to it } }
            .toMap()
    val opened = latest.values.map { it.id }.toSet()

    fun found(text: String) = text.contains(search, ignoreCase = true)
    return Contacts(
        state.bots.filter { found(it.name) },
        latest,
        all.filter { it.agentIds.size > 1 && found(it.title) },
        all.filter { it.agentIds.size <= 1 && it.id !in opened && found(it.title) },
    )
}

@Composable
fun ChatsScreen(
    activity: MainActivity,
    state: TeamState,
    way: Way,
) {
    val w = LocalWords.current
    val colors = LocalColors.current
    var search by rememberSaveable { mutableStateOf("") }
    val contacts = contactsOf(state, search)
    Column(Modifier.fillMaxWidth()) {
        LazyColumn(Modifier.weight(1f).padding(horizontal = 12.dp), verticalArrangement = Arrangement.spacedBy(4.dp)) {
            item { Title(w.conversations, Modifier.padding(start = 4.dp, top = 8.dp, bottom = 6.dp)) }
            item { Field(search, { search = it }, w.openSearch, leading = Icons.search, ring = colors.line) }
            item { Line(state) }
            item {
                Heading(w.yourBots) { IconButton(Icons.plus, w.createBot, { way.go(Place.NewBot) }, drawn = 16.dp) }
            }
            if (state.workspace != null && state.bots.isEmpty()) {
                item { Say(w.app_noBots, Modifier.padding(8.dp), color = colors.muted) }
            }
            items(contacts.bots, key = { "bot-${it.id}" }) { bot ->
                val conversation = contacts.latest[bot.id]
                BotContact(state, bot, conversation) {
                    way.go(if (conversation == null) Place.Chat(null, listOf(bot.id)) else Place.Chat(conversation.id))
                }
            }
            if (contacts.groups.isNotEmpty()) {
                item { Heading(w.groupsTitle) {} }
                items(contacts.groups, key = { it.id }) { group -> GroupContact(state, group) { way.go(Place.Chat(group.id)) } }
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

@Composable
private fun ContactRow(
    name: String,
    line: String,
    tint: Color,
    waiting: Int,
    at: String,
    onClick: () -> Unit,
    lead: @Composable () -> Unit,
) {
    Row(
        Modifier
            .fillMaxWidth()
            .heightIn(min = 62.dp)
            .clip(RoundedCornerShape(18.dp))
            .clickable(role = Role.Button, onClick = onClick)
            .padding(horizontal = 10.dp, vertical = 6.dp),
        Arrangement.spacedBy(12.dp),
        Alignment.CenterVertically,
    ) {
        lead()
        Column(Modifier.weight(1f)) {
            Say(name, weight = FontWeight.SemiBold, lines = 1)
            Say(line, size = LetterSizes.s13, color = tint, lines = 1)
        }
        Column(horizontalAlignment = Alignment.End, verticalArrangement = Arrangement.spacedBy(4.dp)) {
            if (at.isNotEmpty()) Say(at, size = LetterSizes.s12, color = LocalColors.current.muted)
            if (waiting > 0) Count(waiting)
        }
    }
}

@Composable
private fun BotContact(
    state: TeamState,
    bot: Agent,
    conversation: ConversationSummary?,
    open: () -> Unit,
) {
    val w = LocalWords.current
    val colors = LocalColors.current
    val doing = state.stateOf(bot.id, System.currentTimeMillis())
    val waiting =
        state.workspace
            ?.requests
            .orEmpty()
            .filter { it.agentId == bot.id }
    val step =
        state.workspace
            ?.live
            .orEmpty()
            .map { it.activity }
            .find { it.agentId == bot.id && it.state == "working" }
            ?.step
    val request = waiting.firstOrNull()
    val idle = if (doing == "listening" && bot.id == state.assistantId) w.askMe else conversation?.title
    val line =
        when {
            request != null -> w.request(request.approval.kind)
            step != null -> w.doing(step)
            else -> idle ?: bot.role.ifEmpty { w.botState[doing].orEmpty() }
        }
    val tint =
        when {
            request != null -> colors.orangeInk
            step != null -> colors.greenInk
            else -> colors.muted
        }
    ContactRow(bot.name, line, tint, waiting.size, whenOf(request?.at ?: bot.freeSince ?: 0), open) {
        BotFace(bot.shape, colors.named(bot.color), size = 44.dp, state = doing)
    }
}

@Composable
private fun GroupContact(
    state: TeamState,
    group: ConversationSummary,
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
    ContactRow(group.title, line, if (asking != null) colors.orangeInk else colors.muted, group.waiting, "", open) {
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
    }
}
