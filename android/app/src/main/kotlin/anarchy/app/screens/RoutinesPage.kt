// The routines on a phone (web/src/routines/RoutinesPage.svelte): those there are, the ready ones,
// what the bots left for later and what is watched.
package anarchy.app.screens

import anarchy.app.MainActivity
import anarchy.app.graph
import anarchy.app.ui.Button
import anarchy.app.ui.Card
import anarchy.app.ui.Look
import anarchy.app.ui.Say
import anarchy.app.ui.Tag
import anarchy.app.ui.Toggle
import anarchy.shared.contract.Listed
import anarchy.shared.contract.PageCommands
import anarchy.shared.contract.Routine
import anarchy.shared.contract.Wait
import anarchy.shared.generated.Icons
import anarchy.shared.generated.LetterSizes
import anarchy.shared.look.BotFace
import anarchy.shared.look.LocalColors
import anarchy.shared.look.LocalWords
import anarchy.shared.look.inkOf
import anarchy.shared.look.named
import anarchy.shared.look.pageWords
import anarchy.shared.state.PageQuestions
import anarchy.shared.state.TeamState
import anarchy.shared.state.after
import anarchy.shared.things.ROUTINE_EXAMPLES
import anarchy.shared.things.planOf
import anarchy.shared.things.routineState
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.lazy.items
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.alpha
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.unit.dp
import kotlinx.serialization.builtins.ListSerializer

/** How many ready ones are shown before all are asked for. */
private const val SHOWN_EXAMPLES = 3

internal const val NEW_WATCH = "watch"

/** The routines as the server has them, with what still waits to be sent. */
@Composable
internal fun routinesOf(
    activity: MainActivity,
    state: TeamState,
): Listed<Routine>? {
    // Anything that happens may have changed them: a run that ended, another device.
    LaunchedEffect(state.workspace) { activity.graph.tell { read(PageQuestions.routines) } }
    return remember(state.read["routines"], state.writes) {
        state.readAs("routines", Listed.serializer(Routine.serializer()))?.let { it.copy(list = it.list.after(state.writes)) }
    }
}

@Composable
fun RoutinesScreen(
    activity: MainActivity,
    state: TeamState,
    way: Way,
) {
    val w = LocalWords.current
    val pages = pageWords()
    val colors = LocalColors.current
    val routines = routinesOf(activity, state)
    var all by rememberSaveable { mutableStateOf(false) }
    LaunchedEffect(state.workspace) { activity.graph.tell { read(PageQuestions.waits) } }
    val waits =
        remember(state.read["waits"], state.writes) {
            val cancelled = state.writes.filter { it.command.type == "cancelWait" }.map { it.command.fields["id"].toString() }
            state.readAs("waits", ListSerializer(Wait.serializer())).orEmpty().filterNot { "\"${it.id}\"" in cancelled }
        }
    // What is watched has a card of its own.
    val (watches, others) = routines?.list.orEmpty().partition { it.watch != null }
    val botless = state.bots.isEmpty()

    fun open(arg: String) = way.go(Place.Page("rotinas", arg))

    fun turn(
        routine: Routine,
        on: Boolean,
    ) = activity.graph.tell { write(PageCommands.putRoutine(planOf(routine.copy(on = on)))) }

    val actions =
        @Composable {
            if (state.participates && !botless) AddButton(pages.routinesPage_add, "addRoutine") { open(NEW_ONE) }
        }
    PageList(activity, state, way, "rotinas", "routines", actions, 12) {
        if (routines == null) return@PageList
        if (others.isEmpty()) {
            item { Say(if (botless) w.noBot_title else pages.routinesPage_none, color = colors.muted) }
        }
        if (others.isNotEmpty()) item { DayLine(state, others) }
        items(others, key = { it.id }) { routine ->
            val bot = state.agent(routine.agentId)
            val (said, tone) = standing(routine)
            Card(Modifier.clickable(role = Role.Button) { open(routine.id) }, radius = 24.dp, padding = 18.dp) {
                val switch = @Composable {
                    Toggle(pages.routinesPage_turn(routine.name), routine.on, state.participates) { turn(routine, it) }
                }
                Row(Modifier.fillMaxWidth(), Arrangement.spacedBy(12.dp), Alignment.CenterVertically) {
                    // What is off is greyed by its colours, so that its words stay readable.
                    BotFace(
                        bot.shape,
                        colors.named(bot.color),
                        Modifier.alpha(if (routine.on) 1f else 0.6f),
                        44.dp,
                        if (routine.on) routineState(routine, System.currentTimeMillis()) else "resting",
                    )
                    Column(Modifier.weight(1f)) {
                        Say(bot.name, size = LetterSizes.s13, color = colors.muted, lines = 1)
                        Say(
                            routine.name,
                            size = LetterSizes.s16,
                            color = if (routine.on) colors.ink else colors.muted,
                            weight = FontWeight.SemiBold,
                            lines = 2,
                        )
                    }
                    switch()
                }
                Row(Modifier.fillMaxWidth(), Arrangement.spacedBy(8.dp), Alignment.CenterVertically) {
                    Tag(briefWhen(w, pages, routine.`when`), if (routine.on) "blue" else "field", Icons.alarmClock)
                    Say(
                        said,
                        Modifier.weight(1f),
                        LetterSizes.s13,
                        if (tone == "muted") colors.muted else colors.inkOf(tone),
                        align = TextAlign.End,
                    )
                }
            }
        }
        if (state.participates && !botless) {
            item {
                Row(Modifier.fillMaxWidth(), verticalAlignment = Alignment.CenterVertically) {
                    Say(pages.routinesPage_examplesTitle, Modifier.weight(1f), LetterSizes.s16, weight = FontWeight.SemiBold)
                    Button(if (all) pages.routinesPage_seeFewer else pages.routinesPage_seeAll, { all = !all }, look = Look.Quiet)
                }
            }
            val shown = ROUTINE_EXAMPLES.take(if (all) ROUTINE_EXAMPLES.size else SHOWN_EXAMPLES)
            item {
                Examples(
                    state,
                    shown.map { exampleWords(pages, it.key).first to briefWhen(w, pages, it.at) },
                    shown.map { it.color },
                ) { name ->
                    open("$NEW_ONE:${shown.first { exampleWords(pages, it.key).first == name }.key}")
                }
            }
        }
        if (waits.isNotEmpty()) {
            item {
                Column(Modifier.fillMaxWidth(), Arrangement.spacedBy(8.dp)) {
                    Say(pages.routinesPage_waitsTitle, size = LetterSizes.s16, weight = FontWeight.SemiBold)
                    Say(pages.routinesPage_waitsNote, size = LetterSizes.s13, color = colors.muted)
                }
            }
            items(waits, key = { it.id }) { wait -> Waiting(activity, state, way, wait) }
        }
        if (!botless && (state.participates || watches.isNotEmpty())) {
            item {
                Card {
                    Say(pages.watches_title, size = LetterSizes.s16, weight = FontWeight.SemiBold)
                    if (watches.isEmpty()) Say(pages.watches_none, size = LetterSizes.s13, color = colors.muted)
                    watches.forEach { routine ->
                        Row(Modifier.fillMaxWidth(), Arrangement.spacedBy(12.dp), Alignment.CenterVertically) {
                            Column(Modifier.weight(1f).heightIn(min = 52.dp).clickable(role = Role.Button) { open(routine.id) }) {
                                Say(routine.name, weight = FontWeight.SemiBold, lines = 2)
                                Say(watchNote(w, pages, routine), size = LetterSizes.s13, color = colors.muted)
                            }
                            Toggle(pages.routinesPage_turn(routine.name), routine.on, state.participates) { turn(routine, it) }
                        }
                    }
                    if (state.participates) Button(pages.watches_add, { open(NEW_WATCH) }, height = 44.dp)
                }
            }
        }
    }
}

/** One thing a bot is still to come back to. */
@Composable
private fun Waiting(
    activity: MainActivity,
    state: TeamState,
    way: Way,
    wait: Wait,
) {
    val w = LocalWords.current
    val pages = pageWords()
    val colors = LocalColors.current
    val bot = state.agent(wait.agentId)
    val about =
        when (wait.`when`) {
            "page_answers", "page_changed" -> pages.routinesPage_watchingPage(wait.of.substringAfter("://"))
            "file_exists", "file_changed" -> pages.routinesPage_watchingFile(wait.of)
            else -> {
                val title =
                    state.workspace
                        ?.conversations
                        ?.find { it.id == wait.conversationId }
                        ?.title
                pages.routinesPage_waitIn(title.orEmpty()).trim()
            }
        }
    Card(Modifier.clickable(role = Role.Button) { way.go(Place.Chat(wait.conversationId)) }) {
        Faced(bot, 40.dp) {
            Say(wait.note, weight = FontWeight.SemiBold)
            Say(about, size = LetterSizes.s13, color = colors.muted)
            Say(
                if (wait.`when` != null) pages.routinesPage_waitUntil(momentSaid(wait.until)) else momentSaid(wait.until),
                size = LetterSizes.s13,
                color = colors.muted,
            )
        }
        if (state.participates) {
            Button(w.cancel, { activity.graph.tell { write(PageCommands.cancelWait(wait.id)) } }, look = Look.Quiet, height = 44.dp)
        }
    }
}
