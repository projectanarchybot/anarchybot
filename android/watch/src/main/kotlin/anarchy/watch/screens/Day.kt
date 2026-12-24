// The day: what is on, the tasks and the shopping, the summary of the morning and how one is.
package anarchy.watch.screens

import anarchy.shared.contract.Command
import anarchy.shared.contract.Commands
import anarchy.shared.contract.Item
import anarchy.shared.generated.Art
import anarchy.shared.generated.Icons
import anarchy.shared.look.Icon
import anarchy.shared.look.LocalWords
import anarchy.shared.look.named
import anarchy.shared.voice.WAV_HEADER
import anarchy.watch.Page
import anarchy.watch.assistant
import anarchy.watch.data.appointments
import anarchy.watch.data.dayRows
import anarchy.watch.data.look
import anarchy.watch.data.pressing
import anarchy.watch.data.shopping
import anarchy.watch.data.tasks
import anarchy.watch.data.today
import anarchy.watch.ui.Check
import anarchy.watch.ui.Colors
import anarchy.watch.ui.Head
import anarchy.watch.ui.Line
import anarchy.watch.ui.Pill
import anarchy.watch.ui.Say
import anarchy.watch.ui.Screen
import anarchy.watch.ui.Strong
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.unit.dp
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.buildJsonObject
import kotlinx.serialization.json.put

/** Does something to a thing on the server, and reads the day again. */
fun Here.change(command: Command) = graph.tell { ask(command) { graph.day.ask(this) } }

/** Keeps new things: they wait for the network, and the day is read again. */
fun Here.keep(things: List<JsonObject>) =
    graph.tell {
        things.forEach { write(Commands.saveItem(it)) }
        graph.day.ask(this)
    }

@Composable
fun Here.Today() {
    val w = LocalWords.current
    val rows = dayRows(graph.day.items, graph.day.events, w)
    Screen {
        Strong(w.app_watch_label_day, 15f, 20f)
        if (rows.isEmpty()) Say(w.app_watch_nothingToday, color = Colors.muted)
        rows.forEach { row ->
            Line(
                row.title,
                row.sub,
                onClick = row.page?.let { page -> { open(page) } },
                leading = {
                    val (icon, tone) = look(row.kind)
                    Icon(icon, Colors.named(tone), size = 34.dp, lit = true)
                },
            )
        }
        if (state.workspace?.voice == "on") {
            val volume = @Composable { Icon(Icons.volume, Colors.violet, size = 34.dp, lit = true) }
            Line(w.app_heardSummary, onClick = { open(Page.Morning) }, leading = volume)
        }
        assistant(state)?.let { main ->
            Pill(w.app_watch_talk, strong = true, width = 116.dp, icon = Icons.mic) { open(Page.Talk(agentId = main)) }
        }
    }
}

/** Things to tick: what was ticked stays in sight while the screen is open. */
@Composable
private fun Here.Ticks(
    head: String,
    icon: Art,
    tone: String,
    now: List<Item>,
) {
    val w = LocalWords.current
    val shown = remember { now.map { it.id } }
    var ticked by remember { mutableStateOf(setOf<String>()) }
    Screen {
        Head(head, icon, Colors.named(tone))
        shown.forEach { id ->
            val item = graph.day.items.find { it.id == id } ?: now.find { it.id == id }
            val done = id in ticked
            Line(
                item?.title.orEmpty(),
                onClick = {
                    ticked = if (done) ticked - id else ticked + id
                    graph.tell { ask(Commands.finishItem(id, !done)) {} }
                },
                leading = { Check(done, if (done) w.app_watch_done else w.app_watch_notDone) },
            )
        }
    }
}

@Composable
fun Here.Tasks() = Ticks(LocalWords.current.app_watch_forToday, Icons.listChecks, "blue", tasks(graph.day.items))

@Composable
fun Here.Shopping() = Ticks(LocalWords.current.app_watch_shopping, Icons.shoppingBasket, "orange", shopping(graph.day.items))

@Composable
fun Here.Morning() {
    val w = LocalWords.current
    val bot = assistant(state)?.let(state::agent)
    val coming = appointments(graph.day.items, graph.day.events).size
    val bills = pressing(graph.day.items).count { it.kind == "bill" }
    Screen(gap = 9.dp) {
        bot?.let { Face(it, 62.dp, "done") }
        Strong(w.app_watch_goodMorning, 20f, 27f)
        Say("${w.app_watch_appointments(coming)}, ${w.app_watch_bills(bills)}", 14f, 19f, Colors.muted)
        Pill(w.voice_listen, strong = true, width = 116.dp, icon = Icons.volume) { listen("summary") }
    }
}

/** Speaks the first piece of this kind that the server has to be heard. */
fun Here.listen(kind: String) {
    val language = graph.spoken()
    graph.tell {
        listening(language) { listening ->
            val piece =
                listening
                    ?.groups
                    ?.find { it.kind == kind }
                    ?.pieces
                    ?.firstOrNull() ?: return@listening
            graph.player.toggle(piece.id, SPEECH_RATE, WAV_HEADER) { sound("/listen/${piece.id}?language=$language") }
        }
    }
}

@Composable
fun Here.Health() {
    val w = LocalWords.current

    fun tell(how: String) {
        val item =
            buildJsonObject {
                put("kind", "health")
                put("title", how)
                put("date", today())
            }
        change(Commands.saveItem(item))
        pages.back()
    }

    Screen {
        Head(w.app_watch_howAreYou, Icons.heartPulse, Colors.red)
        Line(w.app_watch_well, onClick = { tell(w.app_watch_well) })
        Line(w.app_watch_soSo, onClick = { tell(w.app_watch_soSo) })
        assistant(state)?.let { main ->
            Pill(w.app_watch_tellMore, strong = true, width = 116.dp, icon = Icons.mic) { open(Page.Talk(agentId = main)) }
        }
    }
}
