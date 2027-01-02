// What the bots did for the person, with what can be taken back (web/src/deeds/DeedsCard.svelte).
package anarchy.app.screens

import anarchy.app.MainActivity
import anarchy.app.graph
import anarchy.app.ui.Button
import anarchy.app.ui.Choice
import anarchy.app.ui.IconButton
import anarchy.app.ui.Look
import anarchy.app.ui.Menu
import anarchy.app.ui.Say
import anarchy.app.ui.timeOf
import anarchy.shared.contract.BotPageCommands
import anarchy.shared.contract.Deed
import anarchy.shared.generated.Icons
import anarchy.shared.generated.LetterSizes
import anarchy.shared.generated.PageWords
import anarchy.shared.look.BotFace
import anarchy.shared.look.LocalColors
import anarchy.shared.look.named
import anarchy.shared.look.pageWords
import anarchy.shared.state.PageQuestions
import anarchy.shared.state.TeamState
import android.text.format.DateUtils
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.heightIn
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.platform.testTag
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import kotlinx.serialization.builtins.ListSerializer

/** What was done, as its kind says it. */
internal fun deedSaid(
    pages: PageWords,
    kind: String,
    title: String,
): String =
    when (kind) {
        "noted" -> pages.deeds_kinds_noted(title)
        "dropped" -> pages.deeds_kinds_dropped(title)
        "changed" -> pages.deeds_kinds_changed(title)
        "eventAdded" -> pages.deeds_kinds_eventAdded(title)
        "eventChanged" -> pages.deeds_kinds_eventChanged(title)
        "eventRemoved" -> pages.deeds_kinds_eventRemoved(title)
        "sent" -> pages.deeds_kinds_sent(title)
        "sorted" -> pages.deeds_kinds_sorted(title)
        "left" -> pages.deeds_kinds_left(title)
        "app" -> pages.deeds_kinds_app(title)
        "site" -> pages.deeds_kinds_site(title)
        "adjusted" -> pages.deeds_kinds_adjusted(pages.adjust_names[title] ?: title)
        "learned" -> pages.deeds_kinds_learned(title)
        "paid" -> pages.deeds_kinds_paid(title)
        "helpEntered" -> pages.deeds_kinds_helpEntered()
        "helpPace" -> pages.deeds_kinds_helpPace()
        "helpDefaults" -> pages.deeds_kinds_helpDefaults()
        "helpDefaultsUndone" -> pages.deeds_kinds_helpDefaultsUndone()
        else -> title
    }

private fun comesBack(deed: Deed): Boolean = deed.back == "undo" || deed.back == "forget"

@Composable
internal fun DeedsCard(
    activity: MainActivity,
    state: TeamState,
    /** Without one, what every bot did for the person. */
    id: String?,
) {
    val pages = pageWords()
    val colors = LocalColors.current
    // Asked again as the bots go on working.
    LaunchedEffect(id, state.workspace) { activity.graph.tell { read(PageQuestions.deeds(id)) } }
    val deeds = state.readAs("deeds:${id.orEmpty()}", ListSerializer(Deed.serializer()))
    // The bot whose deeds alone show, chosen among those of all.
    var only by rememberSaveable { mutableStateOf<String?>(null) }
    var undoable by rememberSaveable { mutableStateOf(false) }
    var filtering by rememberSaveable { mutableStateOf(false) }
    var failure by rememberSaveable { mutableStateOf("") }
    val context = LocalContext.current

    fun dayName(at: Long): String =
        when {
            DateUtils.isToday(at) -> pages.deeds_today
            DateUtils.isToday(at + DateUtils.DAY_IN_MILLIS) -> pages.deeds_yesterday
            else -> DateUtils.formatDateTime(context, at, DateUtils.FORMAT_SHOW_DATE or DateUtils.FORMAT_ABBREV_MONTH)
        }

    fun takeBack(deed: Deed) {
        failure = ""
        // What could not be taken back may stand otherwise now.
        val again = { activity.graph.tell { read(PageQuestions.deeds(id)) } }
        activity.change(BotPageCommands.undoDeed(deed.id), {
            failure = it
            again()
        }) { again() }
    }
    val filter = @Composable {
        IconButton(Icons.funnel, pages.deeds_filter, { filtering = true }, size = 44.dp, drawn = 17.dp)
    }
    TitledCard(Icons.history, "violet", pages.deeds_title, filter) {
        Failure(failure)
        val shown = deeds.orEmpty().filter { (!undoable || comesBack(it)) && (only == null || it.agentId == only) }
        if (deeds != null && shown.isEmpty()) Say(pages.deeds_none, size = LetterSizes.s13, color = colors.muted)
        shown.groupBy { dayName(it.at) }.forEach { (day, done) ->
            Say(day, size = LetterSizes.s13, color = colors.muted, weight = FontWeight.Medium)
            done.forEach { deed ->
                val said = deedSaid(pages, deed.kind, deed.title)
                // What no bot did is what a visit of help did.
                val by =
                    when {
                        deed.agentId == null -> pages.deeds_help
                        deed.cause == "yes" -> pages.deeds_causes_yes
                        deed.cause == "routine" -> pages.deeds_causes_routine
                        else -> null
                    }
                Row(
                    Modifier.fillMaxWidth().heightIn(min = 56.dp).testTag("deed"),
                    Arrangement.spacedBy(12.dp),
                    Alignment.CenterVertically,
                ) {
                    val bot = deed.agentId?.let { state.agent(it) }
                    if (bot == null) Tile(Icons.users, "field") else BotFace(bot.shape, colors.named(bot.color), size = 36.dp)
                    Column(Modifier.weight(1f)) {
                        Say(said, weight = FontWeight.SemiBold, lines = 2)
                        Say(listOfNotNull(timeOf(deed.at), by).joinToString(", "), size = LetterSizes.s13, color = colors.muted)
                    }
                    when {
                        deed.back == "never" -> Say(pages.deeds_noWayBack, size = LetterSizes.s13, color = colors.muted)
                        deed.back == "undone" -> Say(pages.deeds_undone, size = LetterSizes.s13, color = colors.muted)
                        state.participates -> {
                            val label = if (deed.back == "forget") pages.deeds_forget else pages.deeds_undo
                            Button(label, { takeBack(deed) }, look = Look.Quiet, height = 44.dp)
                        }
                    }
                }
            }
        }
    }
    if (filtering) {
        val bots =
            if (id == null) {
                deeds
                    .orEmpty()
                    .mapNotNull { it.agentId }
                    .distinct()
                    .map { bot -> Choice(state.agent(bot).name) { only = bot } }
            } else {
                emptyList()
            }
        val choices =
            listOf(
                Choice(pages.deeds_everything) {
                    undoable = false
                    only = null
                },
                Choice(pages.deeds_undoable) { undoable = true },
            ) + bots
        Menu(pages.deeds_filter, choices, { filtering = false })
    }
}
