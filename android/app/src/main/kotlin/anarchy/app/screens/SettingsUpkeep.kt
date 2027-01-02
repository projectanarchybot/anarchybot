// How the bots go about their work, what runs behind them and what keeps them going when a limit
// is tight (web/src/settings/general/PaceCard.svelte, RunningCard.svelte and TightCard.svelte).
package anarchy.app.screens

import anarchy.app.MainActivity
import anarchy.app.ui.Button
import anarchy.app.ui.Entry
import anarchy.app.ui.Look
import anarchy.app.ui.Pick
import anarchy.app.ui.Say
import anarchy.app.ui.Segmented
import anarchy.app.ui.Sheet
import anarchy.app.ui.Submit
import anarchy.app.ui.Toggle
import anarchy.shared.contract.CareCommands
import anarchy.shared.contract.Command
import anarchy.shared.contract.General
import anarchy.shared.contract.Models
import anarchy.shared.contract.PaceKept
import anarchy.shared.contract.ServerSettings
import anarchy.shared.contract.Spare
import anarchy.shared.contract.UpkeepCommands
import anarchy.shared.generated.Icons
import anarchy.shared.generated.LetterSizes
import anarchy.shared.generated.PageWords
import anarchy.shared.look.BotFace
import anarchy.shared.look.LocalColors
import anarchy.shared.look.LocalWords
import anarchy.shared.look.named
import anarchy.shared.look.pageWords
import anarchy.shared.state.TeamState
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.testTag
import androidx.compose.ui.unit.dp
import kotlinx.coroutines.delay

/** What runs behind is asked again this often while it shows. */
private const val RESTING_MS = 10_000L
private const val AUTOMATIC = "auto"
private val COUNTS = listOf(1, 2, 4, 8)
private val KEPT_PARTS = listOf(0, 10, 20, 30, 50)
private val SPARE_FROM = listOf(0, 5, 10, 20)

private const val HOUR_S = 3600L
private const val DAY_S = 86_400L

/** In the largest unit that says something of it. */
private fun lasting(seconds: Long): String =
    when {
        seconds < HOUR_S -> "${(seconds / 60).coerceAtLeast(1)} min"
        seconds < DAY_S -> "${seconds / HOUR_S} h"
        else -> "${seconds / DAY_S} d"
    }

/** How many work at once, what they do by themselves and what is running now. */
@Composable
internal fun PaceCards(
    activity: MainActivity,
    state: TeamState,
    pace: Boolean,
    running: Boolean,
) {
    val w = LocalWords.current
    val serializer = General.serializer()
    val held = told(activity, CareCommands.general(), "general", serializer)

    fun ask(command: Command) {
        held.answer.failure = ""
        held.answer.ask(activity, w, command, "general", serializer)
    }
    LaunchedEffect(Unit) {
        while (true) {
            delay(RESTING_MS)
            ask(CareCommands.general())
        }
    }
    val general = held.value ?: return
    if (running) RunningCard(state, general, ::ask)
    val kept = general.pace
    if (pace && kept != null) PaceCard(kept, held.answer.failure, ::ask)
}

@Composable
private fun RunningCard(
    state: TeamState,
    general: General,
    ask: (Command) -> Unit,
) {
    val pages = pageWords()
    val colors = LocalColors.current
    TitledCard(Icons.play, "pink", pages.settingsPage_groups["rodando"].orEmpty()) {
        if (general.running.isEmpty()) Say(pages.general_nothingRunning, size = LetterSizes.s13, color = colors.muted)
        general.running.forEach { program ->
            val bot = program.agentId?.let { state.agent(it) }
            val since = pages.general_runningSince(bot?.name ?: pages.general_aBot, lasting(program.seconds))
            val face = @Composable {
                if (bot == null) Tile(Icons.play, "field") else BotFace(bot.shape, colors.named(bot.color), size = 36.dp)
            }
            Entry(program.command, since, lead = face) {
                val named = Modifier.described(pages.general_stopNamed(program.command))
                Button(pages.general_stop, { ask(UpkeepCommands.stopProgram(program.pid)) }, named)
            }
        }
    }
}

/** A switch with what it means beside it. */
@Composable
private fun SwitchEntry(
    title: String,
    help: String,
    on: Boolean,
    change: (Boolean) -> Unit,
) = Entry(title, help) { Toggle(title, on, true, change) }

@Composable
private fun PaceCard(
    kept: PaceKept,
    failure: String,
    ask: (Command) -> Unit,
) {
    val pages = pageWords()
    var changing by rememberSaveable { mutableStateOf(false) }
    val set = { next: PaceKept -> ask(UpkeepCommands.setPace(next)) }

    TitledCard(Icons.zap, "blue", pages.settingsPage_groups["ritmo"].orEmpty()) {
        Failure(failure)
        val atOnce = kept.atOnce?.let { pages.general_botsAtOnce(it) } ?: "${pages.general_automatic}, ${kept.automatic}"
        Entry(pages.general_atOnce, atOnce) {
            Button(pages.tight_change, { changing = true }, Modifier.testTag("changeAtOnce").described(pages.general_changeAtOnce))
        }
        SwitchEntry(pages.general_planFirst, pages.general_planFirstHelp, kept.planFirst) { set(kept.copy(planFirst = it)) }
        SwitchEntry(pages.general_learns, pages.general_learnsHelp, kept.learns) { set(kept.copy(learns = it)) }
        SwitchEntry(pages.general_outside, pages.general_outsideHelp, kept.outsideOnTouch) { set(kept.copy(outsideOnTouch = it)) }
        SwitchEntry(pages.general_shortcuts, pages.general_shortcutsHelp, kept.shortcuts) { set(kept.copy(shortcuts = it)) }
    }
    if (changing) {
        var picked by rememberSaveable { mutableStateOf(kept.atOnce?.toString() ?: AUTOMATIC) }
        val counts = (COUNTS + listOfNotNull(kept.atOnce)).distinct().sorted()
        val options = listOf(AUTOMATIC to pages.general_automatic) + counts.map { "$it" to "$it" }
        Sheet(pages.general_atOnce, { changing = false }) {
            Say(pages.general_atOnceAsk, color = LocalColors.current.muted)
            Segmented(pages.general_atOnce, options, picked, { picked = it })
            Submit(pages.form_save, {
                set(kept.copy(atOnce = picked.toIntOrNull()))
                changing = false
            })
        }
    }
}

/** The part of each limit kept for the person and the account that answers when the main one cannot. */
@Composable
internal fun TightCard(
    activity: MainActivity,
    state: TeamState,
) {
    val pages = pageWords()
    val settings = state.readAs("settings", ServerSettings.serializer()) ?: return
    val models = state.workspace?.models ?: Models()
    var changing by rememberSaveable { mutableStateOf("") }
    var failure by rememberSaveable { mutableStateOf("") }
    val kept = settings.keptPercent
    val spare = settings.spare
    val ask = { command: Command ->
        failure = ""
        activity.changeSettings(command, { failure = it }) { changing = "" }
    }

    TitledCard(Icons.shield, "green", pages.settingsPage_groups["aperto"].orEmpty()) {
        Failure(failure)
        Entry(pages.tight_keep, if (kept > 0) pages.tight_keeping("$kept") else pages.tight_keepingNothing) {
            Button(pages.tight_change, { changing = "kept" }, Modifier.described(pages.tight_changeKept))
        }
        val said =
            spare?.let {
                val name = spareName(models, it, pages)
                if (settings.spareAt > 0) pages.tight_answersFrom(name, "${settings.spareAt}") else pages.tight_answers(name)
            }
        Entry(pages.tight_spare, said ?: pages.tight_noSpareNow) {
            Button(pages.tight_change, { changing = "spare" }, Modifier.described(pages.tight_changeSpare))
        }
        Say(pages.tight_waits, size = LetterSizes.s13, color = LocalColors.current.muted)
    }
    when (changing) {
        "kept" -> KeptSheet(kept, failure, { changing = "" }) { ask(UpkeepCommands.setKeptPercent(it)) }
        "spare" -> SpareSheet(models, settings, failure, { changing = "" }) { next, at -> ask(UpkeepCommands.setSpare(next, at)) }
    }
}

private fun engineOf(spare: Spare) = if (spare.engine == "acp") spare.model.substringBefore(':') else spare.engine

private fun spareName(
    models: Models,
    spare: Spare,
    pages: PageWords,
): String {
    val engine = engineOf(spare)
    val program = (ENGINES + models.tools.map { "@${it.id}" to it.name }).find { it.first == engine }?.second
    val model = modelsOf(models, engine, pages).find { it.first == spare.model }?.second ?: spare.model
    // A service is told by the name the person gave it, which its model already carries.
    val both = listOfNotNull(program, model.ifEmpty { null }).joinToString(", ")
    return if (spare.model.startsWith("@") && engine == "codex") model else both
}

@Composable
private fun KeptSheet(
    kept: Int,
    failure: String,
    onClose: () -> Unit,
    save: (Int) -> Unit,
) {
    val pages = pageWords()
    var part by rememberSaveable { mutableStateOf(kept) }
    val options = KEPT_PARTS.map { it to if (it == 0) pages.tight_nothing else "$it%" }
    Sheet(pages.tight_keep, onClose) {
        Failure(failure)
        Say(pages.tight_keepAsk, color = LocalColors.current.muted)
        Segmented(pages.tight_keep, options, part, { part = it })
        Submit(pages.form_save, { save(part) })
    }
}

@Composable
private fun SpareSheet(
    models: Models,
    settings: ServerSettings,
    failure: String,
    onClose: () -> Unit,
    save: (Spare?, Int) -> Unit,
) {
    val pages = pageWords()
    var engine by rememberSaveable { mutableStateOf(settings.spare?.let(::engineOf) ?: "codex") }
    var model by rememberSaveable { mutableStateOf(settings.spare?.model ?: models.codex.firstOrNull().orEmpty()) }
    var from by rememberSaveable { mutableStateOf(settings.spareAt) }
    val engines = ENGINES + models.tools.map { "@${it.id}" to it.name }
    Sheet(pages.tight_spare, onClose) {
        Failure(failure)
        Say(pages.tight_spareAsk, color = LocalColors.current.muted)
        EnginePick(engines, engine, models.tools.size) { next ->
            engine = next
            model = modelsOf(models, next, pages).firstOrNull()?.first.orEmpty()
        }
        Pick(pages.form_model, modelsOf(models, engine, pages), model, Modifier.fillMaxWidth()) { model = it }
        Say(pages.tight_from)
        val froms = SPARE_FROM.map { it to if (it == 0) pages.tight_atTheEnd else "$it%" }
        Segmented(pages.tight_from, froms, from, { from = it })
        if (settings.spare != null) Button(pages.tight_without, { save(null, 0) }, look = Look.Quiet)
        val ran = if (engine.startsWith("@")) "acp" else engine
        Submit(pages.form_save, { save(Spare(ran, model), from) }, enabled = model.isNotEmpty())
    }
}
