// The section "Perfil": who the person is and what their year was, which nobody else is told
// (web/src/settings/sections/Perfil.svelte and ProfileYear.svelte).
package anarchy.app.screens

import anarchy.app.MainActivity
import anarchy.app.graph
import anarchy.app.ui.Button
import anarchy.app.ui.Card
import anarchy.app.ui.Say
import anarchy.app.ui.Title
import anarchy.shared.contract.Agent
import anarchy.shared.contract.MyYear
import anarchy.shared.contract.YouCommands
import anarchy.shared.generated.LetterSizes
import anarchy.shared.generated.PageWords
import anarchy.shared.look.BotFace
import anarchy.shared.look.LocalColors
import anarchy.shared.look.LocalWords
import anarchy.shared.look.named
import anarchy.shared.look.pageWords
import anarchy.shared.state.TeamState
import anarchy.shared.things.byWeekday
import anarchy.shared.things.firstWeekday
import anarchy.shared.things.levels
import anarchy.shared.things.shares
import androidx.compose.foundation.Canvas
import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.FlowRow
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.aspectRatio
import androidx.compose.foundation.layout.fillMaxHeight
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.geometry.CornerRadius
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.platform.testTag
import androidx.compose.ui.semantics.clearAndSetSemantics
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import java.text.NumberFormat
import java.time.DayOfWeek
import java.time.LocalDate
import java.time.ZonedDateTime
import java.time.format.DateTimeFormatter
import java.time.format.TextStyle
import java.util.Locale

private const val SHOWN_BOTS = 5
private const val WEEK = 7

/** The months written under the year, from zero. */
private val MONTHS = listOf(0, 2, 4, 6, 8, 10, 11)

/** The side of a day and the room between two, of the same measure: ten to three, as the web draws it. */
private const val SIDE = 10f
private const val GAP = 3f

@Composable
internal fun ProfileSection(
    activity: MainActivity,
    state: TeamState,
) {
    val w = LocalWords.current
    val pages = pageWords()
    val colors = LocalColors.current
    val name = state.myName.ifEmpty { w.owner }
    val origin =
        activity.graph.session
            ?.server
            ?.origin
    Row(Modifier.fillMaxWidth(), Arrangement.spacedBy(12.dp), Alignment.CenterVertically) {
        YouFace(state, 48.dp)
        Column(Modifier.weight(1f)) {
            Title(name, size = LetterSizes.s18)
            Say(pages.youCard_forBots(state.callsMe ?: name), size = LetterSizes.s13, color = colors.muted)
        }
        // The photo and the names are changed on the web.
        if (origin != null) {
            Button(
                pages.youCard_edit,
                { open(activity, "$origin/#/configuracoes/perfil") },
                Modifier.testTag("editProfile"),
                height = 44.dp,
            )
        }
    }
    val offset = ZonedDateTime.now().offset.totalSeconds / 60
    val year = told(activity, YouCommands.myYear(offset), "myYear", MyYear.serializer()).value
    if (year != null) Year(pages, state, year, Locale.forLanguageTag(w.language))
    if (state.participates) AwayCard(activity, state)
    if (!state.owns) AccountCard(activity)
}

@Composable
private fun Year(
    pages: PageWords,
    state: TeamState,
    year: MyYear,
    locale: Locale,
) {
    val colors = LocalColors.current
    if (!year.ever) {
        Card { Say(pages.profileYear_never, color = colors.muted) }
        return
    }
    val total = year.days.sum()
    val active = year.days.count { it > 0 }
    val today = (year.days.getOrNull(LocalDate.now().dayOfYear - 1) ?: 0) > 0
    val number = NumberFormat.getIntegerInstance(locale)
    FlowRow(Modifier.fillMaxWidth(), Arrangement.spacedBy(8.dp), Arrangement.spacedBy(8.dp)) {
        val each = Modifier.weight(1f).widthIn(min = 100.dp)
        Stat(each, pages.profileYear_requests, number.format(total), pages.profileYear_thisYear)
        Stat(each, pages.profileYear_activeDays, number.format(active), pages.profileYear_thisYear)
        val counted = if (today) pages.profileYear_includingToday else pages.profileYear_untilYesterday
        Stat(each, pages.profileYear_inARow, number.format(year.streak), counted)
    }
    if (total == 0) {
        Card { Say(pages.profileYear_newYear(year.year.toString()), color = colors.muted) }
        return
    }
    Card(spacing = 10.dp) {
        Title(pages.profileYear_activity, size = LetterSizes.s16)
        Squares(year, pages.profileYear_activeIn(active, year.year.toString()))
        val month = DateTimeFormatter.ofPattern("MMM", locale)
        Row(Modifier.fillMaxWidth().clearAndSetSemantics {}, Arrangement.SpaceBetween) {
            MONTHS.forEach { Say(month.format(LocalDate.of(year.year, it + 1, 1)), size = LetterSizes.s12, color = colors.muted) }
        }
    }
    val asked =
        shares(year.bots).mapNotNull { (bot, share) ->
            state.workspace
                ?.agents
                ?.find { it.id == bot.agentId }
                ?.let { Triple(it, bot.requests, share) }
        }
    val top = asked.maxByOrNull { it.second }?.first
    val sums = byWeekday(year.year, year.days)
    // Sunday is the first of the sums and the seventh day of the week.
    val busiest = sums.indexOf(sums.max()).let { DayOfWeek.of(if (it == 0) WEEK else it) }
    Card(spacing = 6.dp) {
        Title(pages.profileYear_highlights, size = LetterSizes.s16)
        if (top != null) Highlighted(pages.profileYear_topBot, top.name)
        Highlighted(pages.profileYear_busiestDay, busiest.getDisplayName(TextStyle.FULL, locale))
        if (top != null) Highlighted(pages.profileYear_provider, TOOL_NAMES[top.engine] ?: top.engine)
    }
    if (asked.isNotEmpty()) {
        Card(spacing = 8.dp) {
            Title(pages.profileYear_perBot, size = LetterSizes.s16)
            asked.take(SHOWN_BOTS).forEach { (bot, _, share) -> Share(bot, share) }
        }
    }
}

@Composable
private fun Stat(
    modifier: Modifier,
    name: String,
    value: String,
    note: String,
) {
    val muted = LocalColors.current.muted
    Card(modifier, radius = 18.dp, padding = 12.dp, spacing = 0.dp) {
        Say(name, size = LetterSizes.s13, color = muted)
        Say(value, size = LetterSizes.s22, weight = FontWeight.SemiBold)
        Say(note, size = LetterSizes.s13, color = muted)
    }
}

/** One square for each day, drawn at once: a column for each week, Sunday on top. */
@Composable
private fun Squares(
    year: MyYear,
    said: String,
) {
    val colors = LocalColors.current
    val first = firstWeekday(year.year)
    val used = levels(year.days)
    val weeks = (first + used.size + WEEK - 1) / WEEK
    val wide = weeks * (SIDE + GAP) - GAP
    val high = WEEK * (SIDE + GAP) - GAP
    val inks = listOf(colors.field, colors.blue.copy(alpha = 0.35f), colors.blue.copy(alpha = 0.65f), colors.blue)
    Canvas(Modifier.fillMaxWidth().aspectRatio(wide / high).semantics { contentDescription = said }) {
        val unit = size.width / wide
        used.forEachIndexed { day, level ->
            val at = first + day
            drawRoundRect(
                inks[level],
                Offset(at / WEEK * (SIDE + GAP) * unit, at % WEEK * (SIDE + GAP) * unit),
                Size(SIDE * unit, SIDE * unit),
                CornerRadius(2 * unit),
            )
        }
    }
}

@Composable
private fun Highlighted(
    name: String,
    value: String,
) = Row(Modifier.fillMaxWidth(), Arrangement.spacedBy(8.dp)) {
    Say(name, Modifier.weight(1f), color = LocalColors.current.muted)
    Say(value, weight = FontWeight.Medium)
}

@Composable
private fun Share(
    bot: Agent,
    share: Int,
) {
    val colors = LocalColors.current
    Row(Modifier.fillMaxWidth(), Arrangement.spacedBy(10.dp), Alignment.CenterVertically) {
        BotFace(bot.shape, colors.named(bot.color), size = 24.dp)
        Say(bot.name, Modifier.width(64.dp), weight = FontWeight.Medium, lines = 1)
        Box(Modifier.weight(1f).height(8.dp).background(colors.field, CircleShape)) {
            Box(Modifier.fillMaxWidth(share / 100f).fillMaxHeight().background(colors.named(bot.color), CircleShape))
        }
        Say("$share%", size = LetterSizes.s13, color = colors.muted)
    }
}
