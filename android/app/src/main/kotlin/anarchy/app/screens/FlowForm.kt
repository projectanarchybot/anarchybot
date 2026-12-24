// One flow as a list from top to bottom, the panel of a step under it (web/src/flows/FlowsPage.svelte,
// PathList.svelte, StepPanel.svelte and RunDialog.svelte): a phone has no room for the path.
package anarchy.app.screens

import anarchy.app.MainActivity
import anarchy.app.graph
import anarchy.app.ui.Button
import anarchy.app.ui.Card
import anarchy.app.ui.Field
import anarchy.app.ui.IconButton
import anarchy.app.ui.Look
import anarchy.app.ui.Pick
import anarchy.app.ui.Say
import anarchy.app.ui.Segmented
import anarchy.app.ui.Sheet
import anarchy.app.ui.Submit
import anarchy.app.ui.stopwatch
import anarchy.shared.contract.Flow
import anarchy.shared.contract.PageCommands
import anarchy.shared.contract.PathStep
import anarchy.shared.contract.RunStep
import anarchy.shared.generated.Icons
import anarchy.shared.generated.LetterSizes
import anarchy.shared.generated.PageWords
import anarchy.shared.look.BotFace
import anarchy.shared.look.LocalColors
import anarchy.shared.look.LocalWords
import anarchy.shared.look.inkOf
import anarchy.shared.look.named
import anarchy.shared.look.pageWords
import anarchy.shared.state.PageQuestions
import anarchy.shared.state.TeamState
import anarchy.shared.state.newId
import anarchy.shared.things.FLOW_EXAMPLES
import anarchy.shared.things.MOST_STEPS
import anarchy.shared.things.MOST_WAYS
import anarchy.shared.things.addStep
import anarchy.shared.things.addWay
import anarchy.shared.things.removeStep
import anarchy.shared.things.removeWay
import anarchy.shared.things.sampleSteps
import anarchy.shared.things.spelled
import anarchy.shared.things.stepsOf
import anarchy.shared.things.swapSteps
import anarchy.shared.things.written
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.selection.selectable
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.testTag
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import anarchy.shared.contract.Way as StepWay

private const val NONE = -1
private const val WHEN_MOST = 120

/** A step of the person in the choice of who does it. */
private const val YOU = "you"

@Composable
private fun beginning(arg: String): Flow {
    val pages = pageWords()
    return remember(arg) {
        // A flow begins with a bot, which the person chooses.
        val new = Flow(newId(), steps = listOf(PathStep(agentId = "")))
        val at = arg.substringAfter(':', "").toIntOrNull() ?: return@remember new
        val example = FLOW_EXAMPLES.getOrNull(at) ?: return@remember new
        val (name, titles, tasks) = sampleWords(pages, at)
        new.copy(name = name, steps = sampleSteps(example, titles, tasks, pages.flows_samples_trip_ifs))
    }
}

@Composable
fun FlowScreen(
    activity: MainActivity,
    state: TeamState,
    way: Way,
    arg: String,
) {
    val flows = flowsOf(activity, state) ?: return
    val isNew = arg.substringBefore(':') == NEW_ONE
    val opened = if (isNew) beginning(arg) else flows.find { it.id == arg }
    if (opened == null) {
        // Removed here or elsewhere.
        LaunchedEffect(arg) { way.back() }
        return
    }
    FlowFields(activity, state, way, flows, opened.copy(steps = spelled(opened.steps)))
}

@Composable
private fun FlowFields(
    activity: MainActivity,
    state: TeamState,
    way: Way,
    flows: List<Flow>,
    opened: Flow,
) {
    val w = LocalWords.current
    val pages = pageWords()
    val colors = LocalColors.current
    val editing = rememberDraft(Flow.serializer(), opened)
    var chosen by rememberSaveable { mutableIntStateOf(if (flows.any { it.id == opened.id }) NONE else 0) }
    var starting by rememberSaveable { mutableStateOf(false) }
    val draft = editing.value
    val kept = flows.find { it.id == draft.id }
    val proposed = kept?.proposed == true
    val changes = state.participates && !proposed
    val unchosen = draft.steps.any { it.agentId == "" }
    // What was changed here is not what is running.
    val run =
        state.workspace
            ?.runs
            ?.find { it.flowId == draft.id && it.state == "running" }
            ?.takeIf { !editing.dirty && it.steps.size == draft.steps.size }

    fun change(
        steps: List<PathStep>,
        open: Int = chosen,
    ) {
        editing.change(draft.copy(steps = steps))
        chosen = open
    }

    fun save() {
        val plan = draft.copy(name = draft.name.trim())
        editing.keep(plan)
        activity.graph.tell {
            write(PageCommands.putFlow(plan.id, plan.name, stepsOf(written(plan.steps))))
            read(PageQuestions.flows)
        }
    }

    fun remove() {
        activity.graph.tell { write(PageCommands.removeFlow(draft.id)) }
        way.back()
    }

    fun runNow() {
        if (editing.dirty || kept == null) save()
        starting = true
    }

    SideForm(
        "flowForm",
        pages.flows_name,
        FormState(draft.name, editing.dirty, unchosen || draft.name.isBlank(), editing.told(state), changes),
        { if (changes) editing.change(draft.copy(name = it)) },
        ::save,
        way::back,
        (pages.flows_runNow to ::runNow).takeIf { !unchosen && draft.name.isNotBlank() },
        kept?.let { Removal(it.name, pages.flows_removeText, ::remove) },
    ) {
        if (proposed && state.participates) {
            Say(pages.flows_proposedNote, size = LetterSizes.s13, color = colors.muted)
            Row(Modifier.fillMaxWidth(), Arrangement.spacedBy(8.dp)) {
                Button(pages.flows_refuse, ::remove, Modifier.weight(1f))
                Button(pages.flows_accept, {
                    activity.graph.tell {
                        write(PageCommands.acceptFlow(draft.id))
                        read(PageQuestions.flows)
                    }
                }, Modifier.weight(1f), Look.Strong)
            }
        }
        draft.steps.forEachIndexed { at, step ->
            val since =
                state.workspace
                    ?.live
                    ?.find { it.conversationId == run?.conversationId && it.activity.agentId == step.agentId }
                    ?.activity
                    ?.takeIf { it.state == "working" }
                    ?.since
            StepNode(state, draft, at, run?.steps?.getOrNull(at), since, at == chosen) { chosen = if (chosen == at) NONE else at }
            val ways = step.ways.orEmpty()
            if (ways.size > 1) {
                ways.forEach {
                    val to = draft.steps.getOrNull(it.to) ?: return@forEach
                    Say("${it.condition.orEmpty()}: ${stepName(pages, to, it.to)}", size = LetterSizes.s13, color = colors.muted)
                }
            }
            if (at == chosen) StepPanel(state, draft, at, changes, ::change)
        }
        if (changes && draft.steps.size < MOST_STEPS) {
            Button(pages.flows_more, {
                val after = if (chosen == NONE) draft.steps.lastIndex else chosen
                change(addStep(draft.steps, after, PathStep(agentId = "")), after + 1)
            }, Modifier.fillMaxWidth())
        }
    }
    if (starting) RunSheet(activity, way, draft.id) { starting = false }
}

/** A step is called by its title, or else by what is to be done in it. */
private fun stepName(
    pages: PageWords,
    step: PathStep,
    at: Int,
): String = step.title ?: step.task.trim().ifEmpty { pages.flows_unnamed(at + 1) }

/** One step of the list: who does it, what it is and how it stands. */
@Composable
private fun StepNode(
    state: TeamState,
    draft: Flow,
    at: Int,
    run: RunStep?,
    /** Since when its bot works on it. */
    since: Long?,
    open: Boolean,
    choose: () -> Unit,
) {
    val w = LocalWords.current
    val pages = pageWords()
    val colors = LocalColors.current
    val step = draft.steps[at]
    val bot = step.agentId?.takeIf { it.isNotEmpty() }?.let(state::agent)
    // What a way says where it is one of several: the words that lead to this step.
    val led =
        draft.steps
            .flatMap {
                it.ways
                    .orEmpty()
                    .takeIf { ways -> ways.size > 1 }
                    .orEmpty()
            }.find { it.to == at }
            ?.condition
    val (said, tone) =
        when (run?.state) {
            "done" -> pages.flows_ready to colors.inkOf("blue")
            "doing" -> {
                val doing = if (since == null) pages.flows_doing else "${pages.flows_doing}, ${stopwatch(rememberNow() - since)}"
                doing to colors.inkOf("green")
            }
            "waiting" -> pages.flows_waiting to colors.inkOf("orange")
            "next" -> (led ?: pages.flows_queued) to colors.muted
            "notTaken" -> (led ?: pages.flows_notTaken) to colors.muted
            else -> {
                val who = bot?.name ?: w.you.takeIf { step.agentId == null }.orEmpty()
                (led ?: if (step.wait) pages.flows_before else who) to colors.muted
            }
        }
    Card(
        Modifier
            .heightIn(min = 72.dp)
            .selectable(open, role = Role.Button, onClick = choose)
            .testTag("step-$at"),
        edge = if (open) colors.blue else colors.line,
    ) {
        Row(Modifier.fillMaxWidth(), Arrangement.spacedBy(10.dp), Alignment.CenterVertically) {
            if (bot != null) BotFace(bot.shape, colors.named(bot.color), size = 44.dp, state = faceState(run?.state))
            Column(Modifier.weight(1f)) {
                Say(stepName(pages, step, at), weight = FontWeight.SemiBold, lines = 2)
                Say(said, size = LetterSizes.s13, color = tone, weight = FontWeight.Medium)
            }
        }
    }
}

/** What the eyes of a bot say of where its step stands. */
private fun faceState(run: String?) =
    when (run) {
        "done" -> "done"
        "doing" -> "working"
        "waiting" -> "waiting"
        null -> "listening"
        else -> "resting"
    }

/** What is changed of one step. */
@Composable
private fun StepPanel(
    state: TeamState,
    draft: Flow,
    at: Int,
    changes: Boolean,
    change: (List<PathStep>, Int) -> Unit,
) {
    val w = LocalWords.current
    val pages = pageWords()
    val colors = LocalColors.current
    val step = draft.steps[at]
    val number = at + 1
    val person = step.agentId == null
    val ways = step.ways.orEmpty()
    val later =
        draft.steps.indices
            .drop(at + 1)
            .map { "$it" to stepName(pages, draft.steps[it], it) }

    fun set(how: PathStep) = change(draft.steps.toMutableList().also { it[at] = how }, at)

    fun setWays(how: List<StepWay>) = set(step.copy(ways = how))
    Card {
        Row(Modifier.fillMaxWidth(), verticalAlignment = Alignment.CenterVertically) {
            Say(pages.flows_who, Modifier.weight(1f), weight = FontWeight.Medium)
            if (changes && at > 0) IconButton(Icons.arrowUp, pages.flows_up, { change(swapSteps(draft.steps, at, at - 1), at - 1) })
            if (changes && at < draft.steps.lastIndex) {
                IconButton(Icons.arrowDown, pages.flows_down, { change(swapSteps(draft.steps, at, at + 1), at + 1) })
            }
        }
        // A flow begins with a bot.
        val who = state.bots.map { it.id to it.name } + listOfNotNull((YOU to w.you).takeIf { at > 0 })
        Pick(pages.flows_agent(number), who, step.agentId ?: YOU, Modifier.testTag("stepWho")) {
            if (changes) set(if (it == YOU) step.copy(agentId = null, wait = false) else step.copy(agentId = it))
        }
        Say(pages.flows_what, weight = FontWeight.Medium)
        Field(
            step.task,
            { if (changes) set(step.copy(task = it)) },
            if (person) pages.flows_yourPlaceholder else pages.flows_taskPlaceholder,
            Modifier.fillMaxWidth().testTag("stepTask"),
            lines = 3,
        )
        if (!person) {
            Say(pages.flows_beforeDoing, weight = FontWeight.Medium)
            Segmented(
                pages.flows_beforeStep(number),
                listOf(true to pages.flows_askFirst, false to pages.flows_straight),
                step.wait,
                { if (changes) set(step.copy(wait = it)) },
            )
        }
        val bot = step.agentId?.takeIf { it.isNotEmpty() }?.let(state::agent)
        val receives = if (person) pages.flows_yoursReceives else bot?.let { pages.flows_receives(it.name) }
        receives?.let { Say(it, size = LetterSizes.s13, color = colors.muted) }
        if (later.isNotEmpty()) {
            Say(pages.flows_after, weight = FontWeight.Medium)
            val rows = ways.ifEmpty { listOf(null) }
            rows.forEachIndexed { position, one ->
                Row(Modifier.fillMaxWidth(), Arrangement.spacedBy(4.dp), Alignment.CenterVertically) {
                    val targets = later + listOfNotNull(("" to pages.flows_end).takeIf { ways.size < 2 })
                    Pick(pages.flows_leadsTo(position + 1), targets, one?.to?.toString().orEmpty(), Modifier.weight(1f)) { to ->
                        if (!changes) return@Pick
                        val next = to.toIntOrNull()
                        setWays(
                            when {
                                next == null -> emptyList()
                                one == null -> listOf(StepWay(next))
                                else -> ways.toMutableList().also { it[position] = one.copy(to = next) }
                            },
                        )
                    }
                    if (ways.size > 1 && changes) {
                        IconButton(Icons.trash, pages.flows_takeWay(position + 1), { change(removeWay(draft.steps, at, position), at) })
                    }
                }
                if (one != null && ways.size > 1) {
                    Field(
                        one.condition.orEmpty(),
                        { said ->
                            if (changes) setWays(ways.toMutableList().also { it[position] = one.copy(condition = said.take(WHEN_MOST)) })
                        },
                        pages.flows_whenPlaceholder,
                        Modifier.fillMaxWidth(),
                    )
                }
            }
        }
        if (!changes) return@Card
        if (ways.size < MOST_WAYS && draft.steps.size < MOST_STEPS && later.isNotEmpty()) {
            Button(pages.flows_addWay, { change(addWay(draft.steps, at, PathStep(agentId = "")), at) }, Modifier.fillMaxWidth())
        }
        if (draft.steps.size > 1) Button(pages.flows_takeStep, { change(removeStep(draft.steps, at), NONE) }, look = Look.Quiet)
    }
}

/** Asks what to run it with, and goes to the conversation where it runs. */
@Composable
private fun RunSheet(
    activity: MainActivity,
    way: Way,
    id: String,
    onClose: () -> Unit,
) {
    val w = LocalWords.current
    val pages = pageWords()
    var request by rememberSaveable { mutableStateOf("") }
    var failure by remember { mutableStateOf<String?>(null) }
    Sheet(pages.flows_runNow, onClose) {
        failure?.let { Say(it, color = LocalColors.current.red) }
        Say(pages.flows_ask, weight = FontWeight.Medium)
        Field(request, { request = it }, "", Modifier.fillMaxWidth().testTag("flowRequest"), lines = 3)
        Submit(pages.flows_start, {
            val conversation = newId()
            activity.graph.tell {
                askOnce(PageCommands.runFlow(id, conversation, newId(), request.trim())) { reply ->
                    if (reply.error == null) {
                        onClose()
                        way.go(Place.Chat(conversation))
                    } else {
                        failure = w.refusal[reply.reason] ?: reply.error
                    }
                }
            }
        }, enabled = request.isNotBlank())
    }
}
