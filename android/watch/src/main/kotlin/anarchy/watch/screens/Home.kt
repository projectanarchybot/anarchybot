// The bots, one row each, and what leads to the rest.
package anarchy.watch.screens

import anarchy.shared.contract.Agent
import anarchy.shared.generated.Art
import anarchy.shared.generated.Icons
import anarchy.shared.link.LinkState
import anarchy.shared.look.Icon
import anarchy.shared.look.LocalWords
import anarchy.shared.state.stateOf
import anarchy.watch.Page
import anarchy.watch.ui.Colors
import anarchy.watch.ui.Line
import anarchy.watch.ui.Pill
import anarchy.watch.ui.Say
import anarchy.watch.ui.Screen
import anarchy.watch.ui.Strong
import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.runtime.Composable
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.unit.dp

/** The conversation one has with a bot alone, the latest one. */
fun Here.talkWith(agentId: String): String? =
    state.workspace
        ?.conversations
        ?.find { it.agentIds == listOf(agentId) }
        ?.id

@Composable
fun Here.Home() {
    val w = LocalWords.current
    val context = LocalContext.current
    Screen {
        Strong(appName("agentes"), 15f, 20f)
        val bots = state.bots
        if (state.workspace == null) {
            Say(if (state.link is LinkState.Offline) w.unreachable else "…", color = Colors.muted)
        } else if (bots.isEmpty()) {
            Say(w.app_noBots, color = Colors.muted)
            Pill(w.app_watch_createOnPhone, strong = true, width = 188.dp) { openOnPhone(context, "#/") }
        } else {
            bots.forEach { BotRow(it) }
            Entry(w.app_watch_label_day, Icons.calendar, Colors.red) { open(Page.Today) }
            Entry(w.app_watch_more, Icons.ellipsis, Colors.ink) { open(Page.More) }
        }
    }
}

/** A row that leads somewhere, with its icon. */
@Composable
private fun Entry(
    name: String,
    icon: Art,
    tone: Color,
    onClick: () -> Unit,
) = Line(name, onClick = onClick, leading = { Icon(icon, tone, size = 32.dp, lit = true) })

@Composable
private fun Here.BotRow(bot: Agent) {
    val w = LocalWords.current
    val now = System.currentTimeMillis()
    val doing = state.stateOf(bot.id, now)
    val request = state.workspace?.requests?.find { it.agentId == bot.id }
    val latest = state.workspace?.conversations?.find { it.agentIds == listOf(bot.id) }
    val sub =
        when {
            request != null -> w.mayISend
            doing == "working" || doing == "thinking" || doing == "done" -> w.botState[doing]
            bot.id == state.assistantId -> w.askMe
            else -> latest?.title?.ifEmpty { null } ?: w.botState["resting"]
        }
    Line(
        bot.name,
        sub,
        onClick = {
            val live = state.workspace?.live?.find { it.activity.agentId == bot.id && it.activity.state == "working" }
            when {
                request != null -> open(Page.Request(request.approval.id))
                live != null -> open(Page.Working(live.conversationId, bot.id))
                doing == "done" && latest != null -> open(Page.Answer(latest.id, finished = true))
                else -> open(Page.Talk(agentId = bot.id))
            }
        },
        leading = { Face(bot, 36.dp, doing) },
        trailing =
            request?.let {
                { Box(Modifier.size(10.dp).background(Colors.orange, CircleShape).semantics { contentDescription = w.mayISend }) }
            },
    )
}

/** What the bots keep and do, each with a screen only when there is something on it. */
@Composable
fun Here.More() {
    val w = LocalWords.current
    val items = graph.day.items
    Screen {
        Strong(w.app_watch_more, 15f, 20f)

        @Composable
        fun row(
            name: String,
            app: String,
            page: Page,
        ) = Line(name, onClick = { open(page) }, leading = { AppIcon(app) })

        row(w.call_phone, "conversas", Page.Calls)
        Entry(w.things_note, Icons.notebookPen, Colors.yellow) { open(Page.Note) }
        if (items.any { it.kind == "task" && it.stage == "todo" }) row(appName("quadro"), "quadro", Page.Board)
        row(appName("rotinas"), "rotinas", Page.Routines)
        row(appName("automacoes"), "automacoes", Page.Automations)
        if (state.workspace
                ?.runs
                .orEmpty()
                .any { it.state == "running" }
        ) {
            row(w.app_watch_mission, "fluxos", Page.Mission)
        }
        row(appName("email"), "email", Page.Mail)
        row(w.app_watch_howAreYou, "saude", Page.Health)
        if (state.workspace?.voice == "on") Entry(w.app_watch_record, Icons.mic, Colors.violet) { open(Page.Record) }
        row(appName("uso"), "uso", Page.Usage)
        Entry(w.app_watch_pauseAll, Icons.pause, Colors.ink) { open(Page.Pause) }
        if (state.owns) Entry(w.app_server, Icons.server, Colors.green) { open(Page.Server) }
    }
}
