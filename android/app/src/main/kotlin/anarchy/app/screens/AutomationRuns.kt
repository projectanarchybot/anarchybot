// What an automation did and would have done (web/src/automations/RunsDialog.svelte,
// UndoDialog.svelte and PastDialog.svelte), with the way back from a run.
package anarchy.app.screens

import anarchy.app.MainActivity
import anarchy.app.ui.Button
import anarchy.app.ui.Look
import anarchy.app.ui.Say
import anarchy.app.ui.Sheet
import anarchy.app.ui.Submit
import anarchy.app.ui.Tag
import anarchy.app.ui.capitalized
import anarchy.shared.contract.Automation
import anarchy.shared.contract.AutomationPast
import anarchy.shared.contract.AutomationRun
import anarchy.shared.contract.PageCommands
import anarchy.shared.contract.PastEntry
import anarchy.shared.contract.RunBack
import anarchy.shared.contract.RunEntry
import anarchy.shared.generated.Art
import anarchy.shared.generated.Icons
import anarchy.shared.generated.Kinds
import anarchy.shared.generated.LetterSizes
import anarchy.shared.generated.PageWords
import anarchy.shared.generated.Words
import anarchy.shared.look.Icon
import anarchy.shared.look.LocalColors
import anarchy.shared.look.LocalWords
import anarchy.shared.look.pageWords
import anarchy.shared.state.TeamState
import anarchy.shared.things.amountIn
import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.testTag
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import kotlinx.serialization.builtins.ListSerializer
import kotlinx.serialization.builtins.PairSerializer
import kotlinx.serialization.json.JsonObject

/** Told one by one before the rest is asked for. */
private const val FIRST_SHOWN = 3

private fun comesBack(entry: RunEntry): Boolean = entry.back == "undo" || entry.back == "forget"

private fun amountOf(entry: RunEntry): String? = entry.amount?.let { amountIn(it.cents, it.currency) }

/** What a run did, as the list of all that bots did says it. */
private fun didWhat(
    pages: PageWords,
    entry: RunEntry,
): String = deedSaid(pages, entry.kind, amountOf(entry) ?: entry.title)

/** What taking one thing back does. */
private fun goesBack(
    w: Words,
    pages: PageWords,
    entry: RunEntry,
): String {
    val things =
        mapOf(
            "task" to pages.automations_things_task,
            "reminder" to pages.automations_things_reminder,
            "entry" to pages.automations_things_entry,
            "bill" to pages.automations_things_bill,
            "expense" to pages.automations_things_expense,
            "appointment" to pages.automations_things_appointment,
            "document" to pages.automations_things_document,
            "parcel" to pages.automations_things_parcel,
            "medicine" to pages.automations_things_medicine,
        )
    val thing = things[entry.itemKind]
    val amount = amountOf(entry)
    val what =
        when {
            entry.itemKind == "expense" && amount != null -> pages.automations_spentOf(amount)
            thing != null -> "$thing “${entry.title}”"
            else -> entry.title
        }
    val said =
        when (entry.kind) {
            "noted" -> pages.automations_goes_noted(what)
            "dropped" -> pages.automations_goes_dropped(what)
            "changed" -> pages.automations_goes_changed(what)
            "eventAdded" -> pages.automations_goes_eventAdded(what)
            "eventChanged" -> pages.automations_goes_eventChanged(what)
            "eventRemoved" -> pages.automations_goes_eventRemoved(what)
            "sorted" -> pages.automations_goes_sorted()
            "adjusted" -> pages.automations_goes_adjusted(what)
            "learned" -> pages.automations_goes_learned(what)
            else -> what
        }
    return w.capitalized(said)
}

/** How one thing that comes back is drawn: by what was done where it is no thing. */
private fun looks(entry: RunEntry): Pair<Art, String> {
    val kind = entry.itemKind
    if (kind == null) {
        when (entry.kind) {
            "eventAdded", "eventChanged", "eventRemoved" -> return Icons.calendar to "violet"
            "sorted" -> return Icons.mail to "blue"
            "adjusted" -> return Icons.settings to "field"
            "learned" -> return Icons.sparkle to "yellow"
        }
    }
    if (kind == "task") return Icons.listChecks to "blue"
    val look = Kinds[kind ?: entry.kind]
    return if (look == null) Icons.zap to "field" else look.icon to look.tone
}

/** The latest runs of one automation, and the way back from each. */
@Composable
internal fun RunsSheet(
    activity: MainActivity,
    state: TeamState,
    way: Way,
    automation: Automation,
    draft: Automation,
    onClose: () -> Unit,
) {
    val w = LocalWords.current
    val pages = pageWords()
    val colors = LocalColors.current
    val asked = remember { Answer<List<RunBack>>() }
    // Asked again whenever one runs or is taken back.
    LaunchedEffect(state.workspace?.automationsRev) {
        asked.ask(activity, w, PageCommands.automationRuns(automation.id), "automationRuns", ListSerializer(RunBack.serializer()))
    }
    val done = asked.value.orEmpty().associateBy { it.seq }
    // The run being asked about before it is taken back, and what was meant to come back and did not.
    val pairs = wired(PairSerializer(AutomationRun.serializer(), RunBack.serializer()))
    var undoing by rememberSaveable(stateSaver = pairs) { mutableStateOf<Pair<AutomationRun, RunBack>?>(null) }
    var stayed by remember { mutableStateOf(emptyList<RunEntry>()) }
    Sheet(pages.automations_latest, onClose) {
        Say(automation.name, color = colors.muted)
        Failure(asked.failure)
        stayed.forEach { Failure(pages.automations_notUndone(it.title)) }
        automation.runs.forEach { run ->
            val back = done[run.seq]
            val undone = run.undoneAt != null || back?.undoneAt != null
            val how = stateOf(pages, run.state)
            val named =
                when {
                    undone -> pages.automations_undone
                    else -> back?.entries?.firstOrNull()?.let { didWhat(pages, it) } ?: how
                }
            val at = w.capitalized(momentSaid(run.at))
            val why = if (run.state == "failed") reasonOf(state, draft, run.reason) else null
            RunLine(
                named,
                listOfNotNull(if (run.state == "done" || named == how) at else "$at: $how", why).joinToString("\n"),
                run.conversationId?.let { id -> { way.go(Place.Chat(id)) } },
            )
            if (state.participates && !undone && back != null && back.entries.any(::comesBack)) {
                Button(pages.deeds_undo, { undoing = run to back }, look = Look.Quiet, height = 44.dp)
            }
        }
    }
    undoing?.let { (run, back) ->
        UndoSheet(activity, automation.id, run.at, back, { undoing = null }) { left ->
            val expected =
                back.entries
                    .filter(::comesBack)
                    .map { it.id }
                    .toSet()
            stayed = left.filter { it.id in expected }
            undoing = null
            asked.ask(activity, w, PageCommands.automationRuns(automation.id), "automationRuns", ListSerializer(RunBack.serializer()))
        }
    }
}

@Composable
private fun UndoSheet(
    activity: MainActivity,
    automationId: String,
    at: Long,
    run: RunBack,
    onClose: () -> Unit,
    /** Told what stayed. */
    done: (List<RunEntry>) -> Unit,
) {
    val w = LocalWords.current
    val pages = pageWords()
    val colors = LocalColors.current
    val asked = remember { Answer<List<RunEntry>>() }
    Sheet(pages.automations_undoTitle(momentSaid(at)), onClose) {
        Failure(asked.failure)
        run.entries.filter(::comesBack).forEach { entry ->
            val where =
                when (entry.itemKind) {
                    "expense" -> pages.automations_heldIn_expense
                    "task" -> pages.automations_heldIn_task
                    else -> entry.list?.let(pages::automations_inList)
                }
            val (art, tone) = looks(entry)
            Row(
                Modifier
                    .fillMaxWidth()
                    .heightIn(min = 56.dp)
                    .background(colors.field, RoundedCornerShape(16.dp))
                    .padding(horizontal = 16.dp, vertical = 10.dp),
                Arrangement.spacedBy(12.dp),
                Alignment.CenterVertically,
            ) {
                Tile(art, tone)
                Column(Modifier.weight(1f)) {
                    Say(goesBack(w, pages, entry), weight = FontWeight.SemiBold)
                    where?.let { Say(it, size = LetterSizes.s13, color = colors.muted) }
                }
            }
        }
        run.entries.filter { it.back == "never" || it.back == "changed" }.forEach { entry ->
            val said =
                when {
                    entry.back == "changed" -> pages.automations_changedStays(entry.title)
                    entry.kind == "sent" -> pages.automations_sentStays(entry.title)
                    else -> pages.automations_stays(didWhat(pages, entry))
                }
            Row(horizontalArrangement = Arrangement.spacedBy(8.dp), verticalAlignment = Alignment.CenterVertically) {
                Icon(if (entry.kind == "sent") Icons.mail else Icons.warning, colors.muted, size = 16.dp)
                Say(said, size = LetterSizes.s13, color = colors.muted)
            }
        }
        Submit(pages.deeds_undo, {
            asked.ask(
                activity,
                w,
                PageCommands.undoRun(automationId, run.seq),
                "runLeft",
                ListSerializer(RunEntry.serializer()),
                done,
            )
        }, Modifier.testTag("undoRun"))
        Button(w.cancel, onClose, Modifier.fillMaxWidth(), Look.Quiet)
    }
}

/** What a plan would have done with the events of the last 30 days. */
@Composable
internal fun PastSheet(
    activity: MainActivity,
    plan: JsonObject,
    /** Nothing where no condition can be said. */
    condition: (() -> Unit)?,
    onClose: () -> Unit,
) {
    val w = LocalWords.current
    val pages = pageWords()
    val colors = LocalColors.current
    val asked = remember { Answer<AutomationPast>() }
    var all by remember { mutableStateOf(false) }
    LaunchedEffect(plan) {
        asked.ask(activity, w, PageCommands.automationPast(plan), "automationPast", AutomationPast.serializer())
    }
    Sheet(pages.automations_pastTitle, onClose) {
        Failure(asked.failure)
        val past = asked.value
        if (past != null) {
            Say(pages.automations_pastCount(past.would), Modifier.testTag("pastCount"), LetterSizes.s18, weight = FontWeight.SemiBold)
            if (past.maybe > 0) Say(pages.automations_pastMaybe(past.maybe), size = LetterSizes.s13, color = colors.muted)
            past.since?.let { Say(pages.automations_pastSince(momentSaid(it)), size = LetterSizes.s13, color = colors.muted) }
            // The times it would have worked, or may have: what "see them" opens.
            val matched = past.entries.filter { it.verdict != "no" }
            val rows = if (all) matched else past.entries.take(FIRST_SHOWN)
            rows.forEach { PastRow(it) }
            if (!all && matched.size > rows.count { it.verdict != "no" }) {
                Button(pages.automations_seeAll(matched.size), { all = true }, Modifier.fillMaxWidth())
            }
        }
        condition?.let { Button(pages.automations_changeCondition, it, Modifier.fillMaxWidth(), Look.Quiet) }
    }
}

@Composable
private fun PastRow(entry: PastEntry) {
    val w = LocalWords.current
    val pages = pageWords()
    Row(Modifier.fillMaxWidth().heightIn(min = 56.dp), Arrangement.spacedBy(12.dp), Alignment.CenterVertically) {
        Column(Modifier.weight(1f)) {
            val day = momentSaid(entry.at)
            Say(entry.title.ifEmpty { pages.automations_untilDay(day.substringBefore(',')) }, weight = FontWeight.Medium, lines = 1)
            Say(w.capitalized(day), size = LetterSizes.s13, color = LocalColors.current.muted)
        }
        when (entry.verdict) {
            "would" -> Tag(pages.automations_verdicts_would, "green")
            "maybe" -> Tag(pages.automations_verdicts_maybe, "yellow")
            else -> Tag(pages.automations_verdicts_no)
        }
    }
}
