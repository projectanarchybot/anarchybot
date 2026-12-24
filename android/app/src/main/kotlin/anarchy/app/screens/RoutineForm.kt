// One routine, made or changed by the simple form of the web (web/src/routines/RoutineForm.svelte).
package anarchy.app.screens

import anarchy.app.MainActivity
import anarchy.app.graph
import anarchy.app.ui.Confirm
import anarchy.app.ui.Say
import anarchy.shared.contract.PageCommands
import anarchy.shared.contract.Routine
import anarchy.shared.contract.Routines
import anarchy.shared.contract.Watch
import anarchy.shared.contract.When
import anarchy.shared.contract.Wire
import anarchy.shared.generated.Icons
import anarchy.shared.generated.LetterSizes
import anarchy.shared.look.LocalColors
import anarchy.shared.look.LocalWords
import anarchy.shared.look.pageWords
import anarchy.shared.state.PageQuestions
import anarchy.shared.state.TeamState
import anarchy.shared.things.ROUTINE_EXAMPLES
import anarchy.shared.things.newRoutine
import anarchy.shared.things.newWatch
import anarchy.shared.things.planOf
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.contentOrNull
import kotlinx.serialization.json.jsonObject
import kotlinx.serialization.json.jsonPrimitive
import java.time.ZoneId
import java.util.UUID

private fun packed(routine: Routine) = Wire.encodeToString(Routine.serializer(), routine)

/** What a new one begins with: nothing, a watch, or a ready one taken by its key. */
@Composable
private fun beginning(arg: String): Routine {
    val pages = pageWords()
    return remember(arg) {
        val id = UUID.randomUUID().toString()
        val zone = ZoneId.systemDefault().id
        if (arg == NEW_WATCH) return@remember newWatch(id, zone)
        val key = arg.substringAfter(':', "")
        val example = ROUTINE_EXAMPLES.find { it.key == key } ?: return@remember newRoutine(id, zone)
        val (name, task) = exampleWords(pages, key)
        val new = newRoutine(id, zone).copy(name = name, task = task, `when` = example.at)
        // What a watch brings is only told when there is something new.
        example.watches?.let { new.copy(watch = Watch(it, detail = pages.routinesPage_examples_news_detail), onlyNews = true) } ?: new
    }
}

@Composable
fun RoutineScreen(
    activity: MainActivity,
    state: TeamState,
    way: Way,
    arg: String,
) {
    val routines = routinesOf(activity, state) ?: return
    val isNew = arg == NEW_WATCH || arg.substringBefore(':') == NEW_ROUTINE
    val opened = if (isNew) beginning(arg) else routines.list.find { it.id == arg }
    if (opened == null) {
        // Removed here or elsewhere.
        LaunchedEffect(arg) { way.back() }
        return
    }
    RoutineFields(activity, state, way, routines, opened)
}

@Composable
private fun RoutineFields(
    activity: MainActivity,
    state: TeamState,
    way: Way,
    routines: Routines,
    opened: Routine,
) {
    val w = LocalWords.current
    val pages = pageWords()
    var kept by rememberSaveable { mutableStateOf(packed(opened)) }
    var saved by rememberSaveable { mutableStateOf(kept) }
    var failure by remember { mutableStateOf<String?>(null) }
    // Told once by the server: kept only while this form is open.
    var address by remember { mutableStateOf<JsonObject?>(null) }
    var replacing by rememberSaveable { mutableStateOf(false) }
    val draft = remember(kept) { Wire.decodeFromString(Routine.serializer(), kept) }
    val routine = routines.list.find { it.id == draft.id }

    fun change(how: Routine) {
        kept = packed(how)
    }

    fun makeAddress() {
        replacing = false
        activity.graph.tell {
            ask(PageCommands.newCallAddress(draft.id)) { reply ->
                address = reply.body["callAddress"]?.jsonObject
                failure = w.refusal[reply.reason] ?: reply.error
                read(PageQuestions.routines)
            }
        }
    }

    /** Saves it and, when asked, runs it at once. */
    fun save(andRun: Boolean = false) {
        // The switch of the list may have changed it meanwhile.
        val plan = draft.copy(name = draft.name.trim(), on = routine?.on ?: true)
        val before = Wire.decodeFromString(Routine.serializer(), saved)
        val needsAddress = plan.`when`.kind == "call" && (routine == null || before.`when`.kind != "call")
        kept = packed(plan)
        saved = kept
        failure = null
        activity.graph.tell {
            write(PageCommands.putRoutine(planOf(plan)))
            if (andRun) write(PageCommands.runRoutine(plan.id))
            read(PageQuestions.routines)
        }
        if (needsAddress) makeAddress()
    }

    val dirty = kept != saved
    val complete = draft.name.isNotBlank() && draft.task.isNotBlank() && (draft.flowId?.isNotEmpty() ?: draft.agentId.isNotEmpty())

    fun runNow() {
        if (dirty) return save(andRun = true)
        activity.graph.tell {
            write(PageCommands.runRoutine(draft.id))
            read(PageQuestions.routines)
        }
    }
    SideForm(
        "routineForm",
        pages.routinesPage_name,
        FormState(draft.name, dirty, !complete, failure ?: state.denied?.let { w.refusal[it] ?: it }, state.participates),
        { change(draft.copy(name = it)) },
        { save() },
        way::back,
        routine?.let { pages.routinesPage_runNow to ::runNow },
        routine?.let {
            Removal(it.name, pages.routinesPage_removeText) {
                activity.graph.tell { write(PageCommands.removeRoutine(it.id)) }
                way.back()
            }
        },
    ) {
        if (routine == null && draft.watch == null && state.participates) {
            WriteCard(activity, state, "routine", pages.write_routine, { toldOf(w, pages, it) }) { form ->
                change(
                    draft.copy(
                        flowId = null,
                        name = form["name"]?.jsonPrimitive?.contentOrNull.orEmpty(),
                        agentId = form["agentId"]?.jsonPrimitive?.contentOrNull.orEmpty(),
                        task = form["task"]?.jsonPrimitive?.contentOrNull.orEmpty(),
                        `when` = form["when"]?.let { Wire.decodeFromJsonElement(When.serializer(), it) } ?: draft.`when`,
                    ),
                )
            }
        }
        RoutineBody(activity, state, draft, ::change)
        if (draft.`when`.kind == "call") {
            CallAddressPart(activity, address, routine != null && !dirty, routines.public) { replacing = true }
        }
        routine?.runs?.takeIf { it.isNotEmpty() }?.let { runs ->
            Say(pages.routinesPage_latest, size = LetterSizes.s13, color = LocalColors.current.muted)
            RunList(runs, way)
        }
    }
    if (replacing) {
        Confirm(
            Icons.retry,
            pages.routinesPage_newAddressTitle,
            pages.routinesPage_newAddressText,
            pages.routinesPage_newAddress,
            ::makeAddress,
            { replacing = false },
        )
    }
}
