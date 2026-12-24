// What a month spent, as the web says it on a phone (web/src/usage): the total, day by day, who
// spent it and what kind of asking it went to.
package anarchy.app.screens

import anarchy.app.MainActivity
import anarchy.app.graph
import anarchy.app.ui.Button
import anarchy.app.ui.Card
import anarchy.app.ui.Meter
import anarchy.app.ui.Pick
import anarchy.app.ui.Say
import anarchy.app.ui.Title
import anarchy.app.ui.shortDay
import anarchy.shared.contract.AgentUsage
import anarchy.shared.contract.MonthUsage
import anarchy.shared.generated.LetterSizes
import anarchy.shared.generated.PageWords
import anarchy.shared.glance.locale
import anarchy.shared.look.LocalColors
import anarchy.shared.look.LocalWords
import anarchy.shared.look.pageWords
import anarchy.shared.state.PageQuestions
import anarchy.shared.state.TeamState
import anarchy.shared.things.dollars
import anarchy.shared.things.forecast
import anarchy.shared.things.spentBy
import androidx.compose.foundation.Canvas
import androidx.compose.foundation.gestures.detectTapGestures
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.geometry.CornerRadius
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.graphics.lerp
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.semantics.ProgressBarRangeInfo
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.progressBarRangeInfo
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.semantics.setProgress
import androidx.compose.ui.semantics.stateDescription
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import java.time.LocalDate
import java.time.YearMonth
import java.time.ZoneId
import java.time.format.TextStyle
import kotlin.math.roundToInt

/** How far back the month can be chosen. */
private const val LISTED = 12

@Composable
fun UsageScreen(
    activity: MainActivity,
    state: TeamState,
    way: Way,
) {
    val w = LocalWords.current
    val pages = pageWords()
    var back by rememberSaveable { mutableIntStateOf(0) }
    val now = YearMonth.now()
    val month = now.minusMonths(back.toLong())
    val offset =
        ZoneId
            .systemDefault()
            .rules
            .getOffset(month.atDay(15).atStartOfDay())
            .totalSeconds / 60
    // Asked again when the month changes and when something more was spent.
    val spent =
        state.workspace
            ?.spend
            ?.usedUsd
    LaunchedEffect(month, spent) { activity.graph.tell { read(PageQuestions.usage(month.toString(), offset)) } }
    val usage = state.readAs("usage:$month", MonthUsage.serializer())

    fun monthTitle(at: YearMonth): String {
        val name = at.month.getDisplayName(TextStyle.FULL_STANDALONE, w.locale)
        val title = name.replaceFirstChar { it.titlecase(w.locale) }
        return if (at.year == now.year) title else "$title ${at.year}"
    }

    PageList(activity, state, way, "uso", "usage", spacing = 12) {
        item {
            val months = (0 until LISTED).map { it.toString() to monthTitle(now.minusMonths(it.toLong())) }
            Pick(pages.usagePage_month, months, back.toString()) { back = it.toInt() }
        }
        if (state.owns) item { Button(pages.limits_title, { way.go(Place.Page("limites")) }, Modifier.fillMaxWidth()) }
        if (usage == null) {
            item { Say(pages.usagePage_loading, color = LocalColors.current.muted) }
            return@PageList
        }
        item { Spent(pages, usage, month, back == 0) }
        item { ByBot(pages, state, usage) }
        if (usage.sources.isNotEmpty()) item { Sources(pages, usage) }
    }
}

/** An amount of the month, told as worked out when part of it was. */
internal fun money(
    pages: PageWords,
    language: String,
    value: Double,
    estimated: Boolean,
): String = dollars(value, language).let { if (estimated) pages.estimated(it) else it }

@Composable
private fun Spent(
    pages: PageWords,
    usage: MonthUsage,
    month: YearMonth,
    current: Boolean,
) {
    val colors = LocalColors.current
    val w = LocalWords.current
    val today = if (current) LocalDate.now().dayOfMonth else null
    var chosen by rememberSaveable(month.toString()) { mutableIntStateOf(-1) }
    val amount = { value: Double -> money(pages, w.language, value, usage.estimated) }
    val ahead = today?.let { forecast(usage.spentUsd, it, usage.days.size) }
    Card {
        Say(pages.usagePage_spent, size = LetterSizes.s13, color = colors.muted)
        Title(amount(usage.spentUsd), size = LetterSizes.s34)
        usage.limitUsd?.let { Say(pages.outOf(dollars(it, w.language)), size = LetterSizes.s13, color = colors.muted) }
        if (usage.days.isNotEmpty()) {
            val at = chosen.takeIf { it >= 0 } ?: ((today ?: usage.days.size) - 1).coerceIn(0, usage.days.lastIndex)
            val date = w.shortDay(month.atDay(at + 1))
            val told =
                if (at + 1 == today) {
                    pages.usagePage_today(today.toString(), amount(usage.days[at]))
                } else {
                    pages.usagePage_on(date, amount(usage.days[at]))
                }
            DayBars(pages.usagePage_byDay, usage.days, at, told) { chosen = it }
            val note = if (chosen < 0 && ahead != null) pages.usagePage_pace(amount(ahead.toDouble())) else told
            Say(note, size = LetterSizes.s13, color = colors.muted)
        }
    }
}

/** A bar for each day, one control for the whole month: a touch or the reader goes from day to day. */
@Composable
private fun DayBars(
    label: String,
    days: List<Double>,
    at: Int,
    told: String,
    choose: (Int) -> Unit,
) {
    val colors = LocalColors.current
    // --blue-faded of web/src/app.css.
    val faded = lerp(colors.panel, colors.blue, 0.56f)
    val most = days.max()
    Canvas(
        Modifier
            .fillMaxWidth()
            .height(96.dp)
            .pointerInput(days.size) {
                detectTapGestures { choose((it.x / size.width * days.size).toInt().coerceIn(0, days.lastIndex)) }
            }.semantics {
                contentDescription = label
                stateDescription = told
                progressBarRangeInfo = ProgressBarRangeInfo(at.toFloat(), 0f..days.lastIndex.toFloat(), days.lastIndex)
                setProgress { wanted ->
                    choose(wanted.roundToInt().coerceIn(0, days.lastIndex))
                    true
                }
            },
    ) {
        val gap = 2.dp.toPx()
        val width = (size.width - gap * (days.size - 1)) / days.size
        days.forEachIndexed { day, value ->
            val high = if (value == 0.0) 2.dp.toPx() else (value / most * size.height).toFloat().coerceAtLeast(4.dp.toPx())
            val ink =
                when {
                    value == 0.0 -> colors.line
                    day == at -> colors.blue
                    else -> faded
                }
            drawRoundRect(ink, Offset(day * (width + gap), size.height - high), Size(width, high), CornerRadius(3.dp.toPx()))
        }
    }
}

@Composable
private fun ByBot(
    pages: PageWords,
    state: TeamState,
    usage: MonthUsage,
) {
    val w = LocalWords.current
    val colors = LocalColors.current
    val lines = spentBy(usage.agents) { state.agent(it).let { bot -> bot.removed || bot.name.isEmpty() } }

    fun spentOf(line: AgentUsage): String {
        val amount = money(pages, w.language, line.spentUsd, line.estimated)
        if (!line.unpriced) return amount
        return if (line.spentUsd == 0.0) pages.usagePage_unknownCost else "$amount, ${pages.usagePage_partUnknown}"
    }

    Card {
        if (lines.isEmpty()) Say(pages.usagePage_nothing, color = colors.muted)
        lines.forEach { line ->
            val answers = pages.usagePage_answerCount(line.turns)
            val limit = line.limitUsd?.takeIf { it > 0 }
            val detail =
                if (limit == null) {
                    answers
                } else {
                    "$answers, ${pages.usagePage_shareOfLimit((line.spentUsd / limit * 100).roundToInt().toString())}"
                }
            val told =
                @Composable {
                    Say(if (line.agentId.isEmpty()) pages.usagePage_removed else state.agent(line.agentId).name, lines = 1)
                    Say(detail, size = LetterSizes.s13, color = colors.muted)
                }
            val end = @Composable { Say(spentOf(line), weight = FontWeight.SemiBold) }
            if (line.agentId.isEmpty()) {
                Row(Modifier.fillMaxWidth(), Arrangement.spacedBy(12.dp), Alignment.CenterVertically) {
                    Column(Modifier.weight(1f)) { told() }
                    end()
                }
            } else {
                Faced(state.agent(line.agentId), 36.dp, after = end) { told() }
            }
        }
    }
}

@Composable
private fun Sources(
    pages: PageWords,
    usage: MonthUsage,
) {
    val w = LocalWords.current
    val colors = LocalColors.current
    Card {
        Title(pages.usagePage_sources, size = LetterSizes.s16)
        usage.sources.forEach { one ->
            val (title, note, ink) =
                when (one.source) {
                    "conversation" ->
                        Triple(pages.usagePage_source_conversation_title, pages.usagePage_source_conversation_note, colors.blue)

                    "unattended" ->
                        Triple(pages.usagePage_source_unattended_title, pages.usagePage_source_unattended_note, colors.orange)

                    else -> Triple(pages.usagePage_source_team_title, pages.usagePage_source_team_note, colors.violet)
                }
            Row(Modifier.fillMaxWidth(), Arrangement.spacedBy(12.dp), Alignment.CenterVertically) {
                Column(Modifier.weight(1f)) {
                    Say(title, weight = FontWeight.SemiBold)
                    Say(note, size = LetterSizes.s13, color = colors.muted)
                }
                Say(money(pages, w.language, one.spentUsd, one.estimated), weight = FontWeight.SemiBold)
            }
            Meter(if (usage.spentUsd > 0) (one.spentUsd / usage.spentUsd).toFloat() else 0f, 40, ink, 14.dp)
        }
    }
}
