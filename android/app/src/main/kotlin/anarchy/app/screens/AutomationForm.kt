// One automation, made or changed block by block, as the sentence of the web
// (web/src/automations/Editor.svelte).
package anarchy.app.screens

import anarchy.app.MainActivity
import anarchy.app.graph
import anarchy.app.ui.Button
import anarchy.app.ui.Look
import anarchy.app.ui.Say
import anarchy.app.ui.Switch
import anarchy.shared.contract.Automation
import anarchy.shared.contract.Commands
import anarchy.shared.contract.Condition
import anarchy.shared.contract.Listed
import anarchy.shared.contract.PageCommands
import anarchy.shared.contract.PathStep
import anarchy.shared.contract.Wire
import anarchy.shared.generated.LetterSizes
import anarchy.shared.generated.PageWords
import anarchy.shared.look.LocalColors
import anarchy.shared.look.LocalWords
import anarchy.shared.look.pageWords
import anarchy.shared.state.PageQuestions
import anarchy.shared.state.TeamState
import anarchy.shared.state.newId
import anarchy.shared.things.AUTOMATION_EXAMPLES
import anarchy.shared.things.newAutomation
import anarchy.shared.things.planOf
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.heightIn
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.unit.dp
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.contentOrNull
import kotlinx.serialization.json.jsonObject
import kotlinx.serialization.json.jsonPrimitive

/** What a new one begins with: nothing of anybody, or a ready one taken by its place. */
@Composable
private fun beginning(arg: String): Automation {
    val pages = pageWords()
    return remember(arg) {
        val new = newAutomation(newId())
        val at = arg.substringAfter(':', "").toIntOrNull() ?: return@remember new
        val (event, _, filters) = AUTOMATION_EXAMPLES.getOrNull(at) ?: return@remember new
        val condition = pages.automations_examples_condition.getOrNull(at).orEmpty()
        new.copy(
            name = pages.automations_examples_name[at],
            event = event,
            filters = filters,
            onlyIf = condition.takeIf { it.isNotEmpty() }?.let { Condition("sentence", text = it) },
            steps = listOf(PathStep(agentId = "", task = pages.automations_examples_does[at])),
        )
    }
}

@Composable
fun AutomationScreen(
    activity: MainActivity,
    state: TeamState,
    way: Way,
    arg: String,
) {
    val automations = automationsOf(activity, state) ?: return
    val isNew = arg.substringBefore(':') == NEW_ONE
    val opened = if (isNew) beginning(arg) else automations.list.find { it.id == arg }
    if (opened == null) {
        // Removed here or elsewhere.
        LaunchedEffect(arg) { way.back() }
        return
    }
    AutomationFields(activity, state, way, automations, opened)
}

@Composable
private fun AutomationFields(
    activity: MainActivity,
    state: TeamState,
    way: Way,
    automations: Listed<Automation>,
    opened: Automation,
) {
    val w = LocalWords.current
    val pages = pageWords()
    val colors = LocalColors.current
    val editing = rememberDraft(Automation.serializer(), opened)
    var testedIn by rememberSaveable { mutableStateOf<String?>(null) }
    var showing by rememberSaveable { mutableStateOf(false) }
    // The plan being looked at with what already happened.
    var looked by remember { mutableStateOf<JsonObject?>(null) }
    val draft = editing.value
    val change = editing::change
    val automation = automations.list.find { it.id == draft.id }
    // The switch of one that exists takes effect at once; of a new one, when it is saved.
    val on = automation?.on ?: draft.on

    fun makeAddress() {
        editing.makeAddress(activity, draft.id)
    }

    fun save() {
        val plan = draft.copy(name = draft.name.trim(), on = on)
        val needsAddress = plan.event == "call" && (automation == null || editing.before.event != "call")
        editing.keep(plan)
        activity.graph.tell {
            write(PageCommands.putAutomation(planOf(plan)))
            read(PageQuestions.automations)
        }
        if (needsAddress) makeAddress()
    }

    fun turn(value: Boolean) {
        if (automation == null) return change(draft.copy(on = value))
        activity.graph.tell {
            write(Commands.setAutomation(automation.id, value))
            read(PageQuestions.automations)
        }
    }

    fun remove() {
        activity.graph.tell { write(PageCommands.removeAutomation(draft.id)) }
        way.back()
    }

    fun test() {
        val conversation = newId()
        testedIn = null
        activity.graph.tell {
            askOnce(PageCommands.testAutomation(planOf(draft), conversation)) { reply ->
                if (reply.error == null) testedIn = conversation else editing.failed(reply.reason, reply.error)
            }
        }
    }

    // Some step of an example still waits for the person to say which bot does it.
    val unchosen = draft.steps.any { it.agentId.isNullOrEmpty() }
    val complete = draft.name.isNotBlank() && !unchosen && draft.steps.all { it.task.isNotBlank() }
    SideForm(
        "automationForm",
        pages.automations_name,
        FormState(draft.name, editing.dirty, !complete, editing.told(state), state.participates),
        { change(draft.copy(name = it)) },
        ::save,
        way::back,
        null,
        automation?.let { Removal(it.name, pages.automations_removeText, ::remove) },
    ) {
        val latest = automation?.runs?.firstOrNull()
        val lastAt = automation?.lastAt
        if (automation != null && automation.times > 0 && lastAt != null) {
            Box(
                Modifier.fillMaxWidth().heightIn(min = 48.dp).clickable(role = Role.Button) { showing = true },
                Alignment.CenterStart,
            ) { Say(pages.automations_ran(automation.times, momentSaid(lastAt)), size = LetterSizes.s13, color = colors.muted) }
        } else {
            Say(pages.automations_never, size = LetterSizes.s13, color = colors.muted)
        }
        if (latest?.state == "failed") {
            val why = reasonOf(state, draft, latest.reason)
            Say(pages.automations_failedLast(why), size = LetterSizes.s13, color = colors.red)
        }
        if (automation?.proposed == true) {
            val replaces = automation.replaces?.let { " " + pages.automations_replaces(it) }.orEmpty()
            Say(pages.automations_proposed + replaces, color = colors.muted)
        }
        automation?.off?.let { off ->
            val said =
                mapOf(
                    "agent" to pages.automations_off_agent,
                    "folder" to pages.automations_off_folder,
                    "often" to pages.automations_off_often,
                    "access" to pages.automations_off_access,
                )
            Say(said[off] ?: off, color = colors.red)
        }
        if (state.participates) {
            if (automation?.proposed == true) {
                Row(Modifier.fillMaxWidth(), Arrangement.spacedBy(8.dp)) {
                    Button(pages.automations_refuse, ::remove, Modifier.weight(1f))
                    Button(pages.automations_accept, { turn(true) }, Modifier.weight(1f), Look.Strong)
                }
            } else {
                Switch(pages.automations_on, on, change = ::turn)
            }
        }
        if (automation == null && state.participates) {
            WriteCard(activity, state, "automation", pages.write_automation, { toldOf(pages, it) }) { form ->
                val plan = form["plan"] ?: return@WriteCard
                change(Wire.decodeFromJsonElement(Automation.serializer(), plan).copy(id = draft.id))
            }
        }
        AutomationBlocks(activity, state, draft, automations, change)
        if (draft.event == "call") {
            val callable = automation != null && automation.event == "call"
            CallAddressPart(activity, editing.address, callable, automations.public, state.advanced, ::makeAddress)
        }
        if (state.participates) {
            Say(testedIn?.let { pages.automations_tested } ?: pages.automations_testNote, color = colors.muted)
            testedIn?.let { Button(pages.automations_see, { way.go(Place.Chat(it)) }, look = Look.Quiet, height = 44.dp) }
            Button(pages.automations_past, { looked = planOf(draft) })
            Button(pages.automations_test, ::test, enabled = !unchosen)
        }
    }
    if (showing && automation != null) RunsSheet(activity, state, way, automation, draft) { showing = false }
    looked?.let { plan ->
        // What did not happen has no condition to change.
        val condition =
            {
                looked = null
                change(draft.copy(onlyIf = draft.onlyIf ?: Condition("sentence")))
            }.takeIf { draft.missing == null && state.participates }
        PastSheet(activity, plan, condition) { looked = null }
    }
}

/** What a sentence made an automation of, as it is read before being used. */
private fun toldOf(
    pages: PageWords,
    form: JsonObject,
): Told? {
    val plan = form["plan"]?.jsonObject ?: return null
    val read = Wire.decodeFromJsonElement(Automation.serializer(), plan)
    val line = eventWords(pages, read.event).let { (lead, word) -> "$lead $word".trim() }
    val name = plan["name"]?.jsonPrimitive?.contentOrNull.orEmpty()
    return Told(
        read.steps
            .firstOrNull()
            ?.agentId
            .orEmpty(),
        line,
        name,
    )
}
