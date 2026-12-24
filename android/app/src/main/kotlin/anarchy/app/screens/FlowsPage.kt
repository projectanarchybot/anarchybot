// The flows on a phone (web/src/flows/FlowList.svelte): those there are, what runs first, and the
// ready ones.
package anarchy.app.screens

import anarchy.app.MainActivity
import anarchy.app.graph
import anarchy.app.ui.BotStack
import anarchy.app.ui.Card
import anarchy.app.ui.Say
import anarchy.app.ui.Tag
import anarchy.app.ui.Title
import anarchy.shared.contract.Flow
import anarchy.shared.generated.LetterSizes
import anarchy.shared.generated.PageWords
import anarchy.shared.look.LocalColors
import anarchy.shared.look.LocalWords
import anarchy.shared.look.inkOf
import anarchy.shared.look.pageWords
import anarchy.shared.state.PageQuestions
import anarchy.shared.state.TeamState
import anarchy.shared.state.edited
import anarchy.shared.things.FLOW_EXAMPLES
import anarchy.shared.things.progressOf
import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.remember
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import kotlinx.serialization.builtins.ListSerializer

/** The name and the steps of a ready one, told column by column: titles and what is done. */
internal fun sampleWords(
    pages: PageWords,
    at: Int,
): Triple<String, List<String>, List<String>> =
    when (at) {
        0 -> Triple(pages.flows_samples_trip_name, pages.flows_samples_trip_steps_0, pages.flows_samples_trip_steps_1)
        1 -> Triple(pages.flows_samples_birthday_name, pages.flows_samples_birthday_steps_0, pages.flows_samples_birthday_steps_1)
        else -> Triple(pages.flows_samples_month_name, pages.flows_samples_month_steps_0, pages.flows_samples_month_steps_1)
    }

/** The flows as the server has them, with what still waits to be sent. */
@Composable
internal fun flowsOf(
    activity: MainActivity,
    state: TeamState,
): List<Flow>? {
    LaunchedEffect(state.workspace?.flowsRev) { activity.graph.tell { read(PageQuestions.flows) } }
    return remember(state.read["flows"], state.writes) {
        state.readAs("flows", ListSerializer(Flow.serializer()))?.edited(state.writes)
    }
}

@Composable
fun FlowsScreen(
    activity: MainActivity,
    state: TeamState,
    way: Way,
) {
    val pages = pageWords()
    val colors = LocalColors.current
    val flows = flowsOf(activity, state)
    val routines = routinesOf(activity, state)?.list.orEmpty()
    val botless = state.bots.isEmpty()
    val w = LocalWords.current

    fun open(arg: String) = way.go(Place.Page("fluxos", arg))

    fun runOf(flow: Flow) =
        state.workspace
            ?.runs
            ?.find { it.flowId == flow.id && it.state == "running" }
    val actions =
        @Composable {
            if (state.participates && !botless) AddButton(pages.flows_add, "addFlow") { open(NEW_ONE) }
        }
    PageList(activity, state, way, "fluxos", "flows", actions, 10) {
        if (flows == null) return@PageList
        if (flows.isEmpty()) {
            item { Say(if (botless) w.noBot_title else pages.flows_none, color = colors.muted) }
        }
        // What is going on comes first, then what waits for the person.
        val ordered = flows.sortedBy { flow -> runOf(flow)?.let { if (it.waiting) 1 else 0 } ?: 2 }
        items(ordered, key = { it.id }) { flow ->
            val run = runOf(flow)
            val routine = routines.find { it.flowId == flow.id && it.on }
            val waits = flow.steps.count { it.wait }
            val more =
                when {
                    routine != null -> pages.flows_byRoutine(routine.name)
                    waits > 0 -> pages.flows_waits(waits)
                    else -> ""
                }
            val steps = pages.flows_steps(flow.steps.size)
            val faces =
                flow.steps
                    .mapNotNull { it.agentId?.takeIf(String::isNotEmpty) }
                    .distinct()
                    .map { state.agent(it) }
            Card(Modifier.clickable(role = Role.Button) { open(flow.id) }, radius = 20.dp, padding = 13.dp) {
                Row(Modifier.fillMaxWidth().heightIn(min = 50.dp), Arrangement.spacedBy(14.dp), Alignment.CenterVertically) {
                    BotStack(faces, 32.dp)
                    Column(Modifier.weight(1f)) {
                        Say(flow.name, weight = FontWeight.SemiBold, lines = 2)
                        Say(if (more.isEmpty()) steps else "$steps, $more", size = LetterSizes.s13, color = colors.muted, lines = 2)
                    }
                    when {
                        flow.proposed -> Tag(pages.flows_proposed, "blue")
                        run?.waiting == true -> Tag(pages.flows_waiting, "orange")
                        run != null -> {
                            val (at, of) = progressOf(run)
                            Row(horizontalArrangement = Arrangement.spacedBy(6.dp), verticalAlignment = Alignment.CenterVertically) {
                                Box(Modifier.size(8.dp).background(colors.green, CircleShape))
                                Say(
                                    pages.flows_atStep(at, of),
                                    size = LetterSizes.s13,
                                    color = colors.inkOf("green"),
                                    weight = FontWeight.Medium,
                                )
                            }
                        }
                        routine != null -> Say(standing(routine).first, size = LetterSizes.s13, color = colors.muted)
                    }
                }
            }
        }
        if (state.participates && !botless) {
            item {
                Column(Modifier.fillMaxWidth().padding(top = 6.dp), Arrangement.spacedBy(8.dp)) {
                    Title(pages.flows_examplesTitle, size = LetterSizes.s16)
                    val names = FLOW_EXAMPLES.indices.map { sampleWords(pages, it).first }
                    val told = FLOW_EXAMPLES.map { pages.flows_steps(it.who.size) }
                    Examples(state, names.zip(told), FLOW_EXAMPLES.map { it.color }) { open("$NEW_ONE:${names.indexOf(it)}") }
                }
            }
        }
    }
}
