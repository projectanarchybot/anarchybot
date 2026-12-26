// What the bots run and keep: the board, routines, automations, missions, the accounts they work
// with, pausing them all and the care of the server.
package anarchy.watch.screens

import anarchy.shared.contract.AccountLimit
import anarchy.shared.contract.Automation
import anarchy.shared.contract.Checkup
import anarchy.shared.contract.Commands
import anarchy.shared.contract.Listed
import anarchy.shared.contract.Routine
import anarchy.shared.generated.Icons
import anarchy.shared.link.LinkState
import anarchy.shared.look.BrandMark
import anarchy.shared.look.Icon
import anarchy.shared.look.LocalWords
import anarchy.shared.look.brand
import anarchy.watch.Page
import anarchy.watch.data.dayName
import anarchy.watch.data.time
import anarchy.watch.ui.Both
import anarchy.watch.ui.Check
import anarchy.watch.ui.Colors
import anarchy.watch.ui.Line
import anarchy.watch.ui.Pill
import anarchy.watch.ui.Ring
import anarchy.watch.ui.Say
import anarchy.watch.ui.Screen
import anarchy.watch.ui.Small
import anarchy.watch.ui.Strong
import anarchy.watch.ui.Switch
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Row
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.unit.dp
import kotlinx.serialization.builtins.ListSerializer
import java.time.Instant
import java.time.ZoneId
import kotlin.math.roundToInt

private const val HOUR_MS = 3_600_000L

private fun day(at: Long): String =
    dayName(
        Instant
            .ofEpochMilli(at)
            .atZone(ZoneId.systemDefault())
            .toLocalDate()
            .toString(),
    )

@Composable
fun Here.Board() {
    val w = LocalWords.current
    val cards = graph.day.items.filter { it.kind == "task" && it.stage == "todo" }
    var picked by remember { mutableStateOf<String?>(null) }
    val chosen = cards.find { it.id == picked } ?: cards.firstOrNull()
    Screen {
        Strong(w.app_watch_toDo, 15f, 20f)
        cards.forEach { card ->
            val bot = card.agentId?.let(state::agent)
            Line(
                card.title,
                bot?.name,
                onClick = { picked = card.id },
                leading = bot?.let { { Face(it, 32.dp) } },
                trailing = if (card.id == chosen?.id) ({ Check(true, w.app_watch_start) }) else null,
            )
        }
        chosen?.let { card ->
            Pill(w.app_watch_start, strong = true, width = 116.dp) {
                graph.day.change(card.id) { it.copy(stage = "doing") }
                change(Commands.startItem(card.id))
                pages.back()
            }
        }
    }
}

@Composable
fun Here.Routines() {
    val w = LocalWords.current
    var ran by remember { mutableStateOf(setOf<String>()) }
    val routines = asked("routines", Listed.serializer(Routine.serializer())) { Commands.routines() }?.list
    Screen {
        Strong(appName("rotinas"), 15f, 20f)
        if (routines?.isEmpty() == true) Say(w.routinesPage_none, color = Colors.muted)
        routines?.forEach { routine ->
            val next = routine.next?.takeIf { routine.on }?.let { "${day(it)}, ${time(it)}" }
            Line(
                routine.name,
                if (routine.id in ran) w.botState["working"] else next,
                label = w.app_watch_run,
                onClick = {
                    ran = ran + routine.id
                    graph.tell { ask(Commands.runRoutine(routine.id)) {} }
                },
                leading = { AppIcon("rotinas") },
                trailing = { Icon(Icons.play, Colors.ink, size = 20.dp) },
            )
        }
    }
}

@Composable
fun Here.Automations() {
    val w = LocalWords.current
    var turned by remember { mutableStateOf(mapOf<String, Boolean>()) }
    val automations = asked("automations", Listed.serializer(Automation.serializer())) { Commands.automations() }?.list
    Screen {
        Strong(appName("automacoes"), 15f, 20f)
        if (automations?.isEmpty() == true) Say(w.automations_none, color = Colors.muted)
        automations?.forEach { automation ->
            val on = turned[automation.id] ?: automation.on
            Line(
                automation.name,
                onClick = {
                    turned = turned + (automation.id to !on)
                    graph.tell { ask(Commands.setAutomation(automation.id, !on)) {} }
                },
                leading = { AppIcon("automacoes") },
                trailing = { Switch(on) },
            )
        }
    }
}

/** Flows on their way, each at the step it is in. */
@Composable
fun Here.Mission() {
    val w = LocalWords.current
    val running =
        state.workspace
            ?.runs
            .orEmpty()
            .filter { it.state == "running" }
    Screen(gap = 9.dp) {
        running.forEach { run ->
            val total = run.steps.size.coerceAtLeast(1)
            Ring(run.step.toFloat() / total, Colors.violet) {
                val bot = run.steps.getOrNull(run.step)?.agentId
                if (bot == null) AppIcon("fluxos", 44.dp) else Face(state.agent(bot), 52.dp, "working")
            }
            Strong(run.name, 17f, 23f)
            Small(w.app_watch_stepOf(run.step + 1, total))
            val request = state.workspace?.requests?.find { it.conversationId == run.conversationId }
            request?.let { Pill(w.botState["waiting"].orEmpty(), strong = true, width = 172.dp) { open(Page.Request(it.approval.id)) } }
        }
    }
}

/** The account in use that is closest to its limit. */
@Composable
fun Here.Usage() {
    val w = LocalWords.current
    val accounts = asked("accountLimits", ListSerializer(AccountLimit.serializer())) { Commands.accountLimits() }.orEmpty()
    val account = accounts.find { it.inUse } ?: accounts.firstOrNull()
    val window = account?.windows?.maxByOrNull { it.usedPercent ?: 0.0 }
    // The name the person gave it, or else that of the tool.
    val called = account?.run { name.ifEmpty { engine.orEmpty().replaceFirstChar(Char::uppercase) } }
    val brand = account?.brand()
    Screen(gap = 10.dp) {
        val used = window?.usedPercent
        if (account == null || used == null) {
            Strong(appName("uso"), 15f, 20f)
            called?.let { Called(it, brand) }
            Say("—", color = Colors.muted)
        } else {
            Ring((used / 100).toFloat(), Colors.green, 150.dp) {
                Strong("${used.roundToInt()}%", 30f, 38f)
                called?.let { Called(it, brand) }
            }
            window.resetsAt?.let { Small(w.app_watch_renews("${day(it)}, ${time(it)}")) }
        }
    }
}

/** The name of an account, with the mark of whose it is. */
@Composable
private fun Called(
    name: String,
    brand: String?,
) {
    Row(horizontalArrangement = Arrangement.spacedBy(5.dp), verticalAlignment = Alignment.CenterVertically) {
        BrandMark(brand, 14.dp, Colors.line)
        Small(name)
    }
}

@Composable
fun Here.Pause() {
    val w = LocalWords.current
    val bots = state.bots
    val working =
        state.workspace
            ?.live
            .orEmpty()
            .filter { it.activity.state == "working" }
            .map { it.activity.agentId }
            .toSet()
            .size
    var done by remember { mutableStateOf(false) }

    fun pause(until: Long?) {
        graph.tell { ask(Commands.pause(bots.map { it.id }, until)) {} }
        done = true
    }

    Screen(gap = 10.dp) {
        Row(horizontalArrangement = Arrangement.spacedBy((-10).dp)) { bots.take(3).forEach { Face(it, 46.dp, "resting") } }
        if (done) {
            Strong(w.app_watch_paused)
        } else {
            Strong(w.app_watch_pauseAsk)
            Small(w.app_watch_areWorking(working))
            Both {
                Pill(w.app_watch_anHour) { pause(System.currentTimeMillis() + HOUR_MS) }
                Pill(w.app_watch_pause, strong = true) { pause(null) }
            }
        }
    }
}

@Composable
fun Here.ServerCare() {
    val w = LocalWords.current
    val context = LocalContext.current
    var again by remember { mutableIntStateOf(0) }
    val care = asked("care", Checkup.serializer(), again) { Commands.checkup() }
    Screen(gap = 9.dp) {
        val problems = care?.problems.orEmpty()
        Icon(Icons.server, if (problems.isEmpty()) Colors.green else Colors.orange, size = 48.dp, lit = true)
        when {
            care == null -> Strong(if (state.link == LinkState.Online) "…" else w.unreachable, 17f, 23f)
            problems.isEmpty() -> Strong(w.app_watch_allWell)
            else -> {
                Strong(w.app_watch_problems(problems.size))
                Pill(w.app_watch_openOnPhone, strong = true, width = 172.dp) { openOnPhone(context, "#/") }
            }
        }
        if (care == null) Pill(w.app_watch_run) { again++ }
    }
}
