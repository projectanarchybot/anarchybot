// Looking for words in the conversations, a bot by its name after an @, and what is left to read or
// pinned (web/src/search).
package anarchy.app.screens

import anarchy.app.MainActivity
import anarchy.app.graph
import anarchy.app.ui.Field
import anarchy.app.ui.IconButton
import anarchy.app.ui.Say
import anarchy.app.ui.Segmented
import anarchy.app.ui.whenOf
import anarchy.shared.contract.Commands
import anarchy.shared.contract.ConversationSummary
import anarchy.shared.contract.Found
import anarchy.shared.contract.Wire
import anarchy.shared.generated.Icons
import anarchy.shared.generated.LetterSizes
import anarchy.shared.generated.Words
import anarchy.shared.look.BotFace
import anarchy.shared.look.Icon
import anarchy.shared.look.LocalColors
import anarchy.shared.look.LocalWords
import anarchy.shared.look.named
import anarchy.shared.look.style
import anarchy.shared.state.TeamState
import anarchy.shared.state.stateOf
import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.text.BasicText
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.platform.testTag
import androidx.compose.ui.semantics.LiveRegionMode
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.liveRegion
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.SpanStyle
import androidx.compose.ui.text.buildAnnotatedString
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.text.withStyle
import androidx.compose.ui.unit.dp
import kotlinx.coroutines.delay
import kotlinx.serialization.builtins.ListSerializer
import java.text.Normalizer

/** Long enough not to ask at every letter of a word being typed. */
private const val PAUSE_MS = 80L

/** Without accents nor capitals. */
private fun plain(text: String) =
    Normalizer
        .normalize(text, Normalizer.Form.NFD)
        .replace(Regex("\\p{M}+"), "")
        .lowercase()

/** A bot called by name, or a conversation kept to be read or pinned. */
private class Hit(
    val key: String,
    val agentId: String?,
    val title: String,
    val note: String,
    val conversationId: String?,
    val unread: Boolean,
)

private fun botLines(
    state: TeamState,
    words: Words,
    name: String,
): List<Hit> =
    state.bots.filter { plain(it.name).startsWith(plain(name)) }.map { bot ->
        val conversation = state.workspace?.conversations?.find { it.agentIds == listOf(bot.id) }
        Hit(bot.id, bot.id, words.contacts_talkTo(bot.name), words.contacts_opens, conversation?.id, unread = false)
    }

private fun keptLines(
    state: TeamState,
    unread: Boolean,
    typed: String,
): List<Hit> {
    val order = state.arranged
    val all = state.workspace?.conversations.orEmpty()
    val pinnedBots = order.bots.filter { it.pinned }.mapNotNull { bot -> all.find { it.agentIds == listOf(bot.id) }?.id }
    val chosen = (if (unread) order.unread else order.groups + pinnedBots).toSet()

    fun line(one: ConversationSummary): Hit {
        val names = one.agentIds.joinToString(", ") { state.agent(it).name }
        val note = listOf(names, one.latest).filter { it.isNotEmpty() }.joinToString(", ")
        return Hit(one.id, one.agentIds.firstOrNull(), one.title, note, one.id, one.id in order.unread)
    }
    return all
        .filter { it.id in chosen }
        .map(::line)
        .filter { plain("${it.title} ${it.note}").contains(plain(typed)) }
}

@Composable
fun SearchScreen(
    activity: MainActivity,
    state: TeamState,
    way: Way,
) {
    val w = LocalWords.current
    val colors = LocalColors.current
    var text by rememberSaveable { mutableStateOf("") }
    var show by rememberSaveable { mutableStateOf("all") }
    var here by rememberSaveable { mutableStateOf(false) }
    var found by remember { mutableStateOf(emptyList<Found>()) }
    var asked by remember { mutableStateOf(false) }
    // An @ calls a bot by name instead of looking for words.
    val calling = text.startsWith("@")
    val typed = (if (calling) text.drop(1) else text).trim()
    val project = state.workspace?.project?.id

    LaunchedEffect(text, show, here) {
        found = emptyList()
        asked = false
        val words = text.trim()
        if (words.isEmpty() || calling || show != "all") return@LaunchedEffect
        delay(PAUSE_MS)
        val command = Commands.search(words, project.takeIf { here })
        activity.graph.tell {
            ask(command) { reply ->
                if (words != text.trim()) return@ask
                val list = reply.body["found"] ?: return@ask
                found = Wire.decodeFromJsonElement(ListSerializer(Found.serializer()), list)
                asked = true
            }
        }
    }

    val called = if (calling) botLines(state, w, typed) else emptyList()
    val lines = if (show == "all") called else called + keptLines(state, show == "unread", typed)

    fun open(
        conversationId: String?,
        agentId: String?,
        messageId: String? = null,
    ) = way.go(
        if (conversationId == null) Place.Chat(null, listOfNotNull(agentId)) else Place.Chat(conversationId, seek = messageId),
    )

    Row(
        Modifier.fillMaxWidth().padding(start = 8.dp, end = 16.dp, top = 6.dp),
        Arrangement.spacedBy(4.dp),
        Alignment.CenterVertically,
    ) {
        IconButton(Icons.chevronLeft, w.back, way::back, size = 44.dp, drawn = 22.dp)
        Field(text, { text = it }, w.search_field, Modifier.weight(1f).testTag("searchField"), leading = Icons.search, ring = colors.line)
    }
    LazyColumn(Modifier.fillMaxSize().padding(horizontal = 16.dp), verticalArrangement = Arrangement.spacedBy(8.dp)) {
        item {
            val unread = keptLines(state, true, "").size
            val options = listOf("all" to w.contacts_all, "unread" to w.contacts_unread(unread), "pinned" to w.contacts_pinned)
            Segmented(w.contacts_show, options, show, { show = it }, Modifier.padding(top = 8.dp))
        }
        if (show == "all" && !calling) {
            item {
                Segmented(w.search_where, listOf(false to w.search_everywhere, true to w.search_here), here, { here = it })
            }
        }
        val nothing =
            when {
                lines.isNotEmpty() -> null
                calling -> w.contacts_noBot
                show == "unread" -> w.contacts_noUnread
                show == "pinned" -> w.contacts_noPinned
                else -> null
            }
        val status =
            nothing ?: if (lines.isNotEmpty()) {
                w.contacts_found(lines.size + found.size)
            } else if (asked) {
                w.search_results(found.size)
            } else {
                ""
            }
        if (status.isNotEmpty()) {
            item {
                Say(status, Modifier.padding(horizontal = 6.dp).semantics { liveRegion = LiveRegionMode.Polite }, color = colors.muted)
            }
        }
        items(lines, key = { "line-${it.key}" }) { line ->
            Row(
                Modifier
                    .fillMaxWidth()
                    .heightIn(min = 60.dp)
                    .clip(RoundedCornerShape(18.dp))
                    .background(colors.field)
                    .clickable(role = Role.Button) { open(line.conversationId, line.agentId) }
                    .padding(horizontal = 14.dp, vertical = 8.dp),
                Arrangement.spacedBy(12.dp),
                Alignment.CenterVertically,
            ) {
                Face(state, line.agentId)
                Column(Modifier.weight(1f)) {
                    Say(line.title, weight = FontWeight.SemiBold, lines = 1)
                    Say(line.note, size = LetterSizes.s13, color = colors.muted, lines = 1)
                }
                if (line.unread) {
                    val mark = Modifier.size(10.dp).background(colors.orange, CircleShape)
                    Box(mark.semantics { contentDescription = w.unread })
                }
            }
        }
        items(found, key = { it.messageId }) { one ->
            Row(
                Modifier
                    .fillMaxWidth()
                    .clip(RoundedCornerShape(18.dp))
                    .clickable(role = Role.Button) {
                        if (one.projectId.isNotEmpty() && one.projectId != project) activity.graph.tell { openProject(one.projectId) }
                        open(one.conversationId, null, one.messageId)
                    }.padding(vertical = 12.dp),
                Arrangement.spacedBy(14.dp),
            ) {
                Face(state, one.agentId)
                Column(Modifier.weight(1f)) {
                    Row(Modifier.fillMaxWidth(), Arrangement.spacedBy(12.dp), Alignment.Bottom) {
                        Say(one.title, Modifier.weight(1f), weight = FontWeight.SemiBold, lines = 1)
                        Say(whenOf(one.at).replaceFirstChar(Char::uppercase), size = LetterSizes.s13, color = colors.muted)
                    }
                    val piece =
                        buildAnnotatedString {
                            append(one.before)
                            withStyle(SpanStyle(color = colors.ink, fontWeight = FontWeight.SemiBold)) { append(one.match) }
                            append(one.after)
                        }
                    BasicText(piece, style = LetterSizes.s15.style(colors.muted), maxLines = 2, overflow = TextOverflow.Ellipsis)
                }
            }
        }
    }
}

/** The bot who wrote, or the person. */
@Composable
private fun Face(
    state: TeamState,
    agentId: String?,
) {
    val colors = LocalColors.current
    if (agentId == null) {
        Icon(Icons.user, colors.muted, size = 36.dp)
    } else {
        val agent = state.agent(agentId)
        BotFace(agent.shape, colors.named(agent.color), size = 36.dp, state = state.stateOf(agentId, System.currentTimeMillis()))
    }
}
