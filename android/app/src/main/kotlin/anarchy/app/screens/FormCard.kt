// What a form opened by a link brought, as a card (web/src/conversation/FormCard.svelte).
package anarchy.app.screens

import anarchy.app.ui.Card
import anarchy.app.ui.Say
import anarchy.shared.contract.ArrivedForm
import anarchy.shared.generated.LetterSizes
import anarchy.shared.glance.locale
import anarchy.shared.look.BotFace
import anarchy.shared.look.LocalColors
import anarchy.shared.look.LocalWords
import anarchy.shared.look.named
import anarchy.shared.look.pageWords
import anarchy.shared.state.TeamState
import anarchy.shared.things.monthSaid
import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.runtime.Composable
import androidx.compose.runtime.remember
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.unit.dp
import java.time.Instant
import java.time.LocalDate
import java.time.ZoneId
import java.time.format.TextStyle

/** For how long it is said to have arrived just now. */
private const val RECENT_MS = 10 * 60_000L

/** Past this an answer goes under its question. */
private const val SHORT = 40

@Composable
internal fun FormCard(
    state: TeamState,
    form: ArrivedForm,
    at: Long,
    running: Boolean,
) {
    val w = LocalWords.current
    val pages = pageWords()
    val colors = LocalColors.current
    val bot = state.agent(form.agentId)
    // Looked at once: a card does not move by itself.
    val recent = remember(at) { System.currentTimeMillis() - at < RECENT_MS }
    // Pictures are under the card, as files are.
    val rows = form.answers.filter { it.kind != "picture" && it.value != form.from }

    /** A day is written `YYYY-MM-DD`, and said as people say it. */
    fun onDay(value: String): String {
        val day = runCatching { LocalDate.parse(value) }.getOrNull() ?: return value
        val arrived = Instant.ofEpochMilli(at).atZone(ZoneId.systemDefault()).toLocalDate()
        val near = day.year == arrived.year && day.month == arrived.month
        val written =
            day
                .atStartOfDay(ZoneId.systemDefault())
                .toInstant()
                .toEpochMilli()
        val weekday = day.dayOfWeek.getDisplayName(TextStyle.FULL, w.locale)
        return pages.flowForm_onDay(weekday, day.dayOfMonth.toString(), w.monthSaid(written, arrived), near)
    }

    Card(radius = 24.dp, padding = 20.dp, spacing = 14.dp) {
        Row(horizontalArrangement = Arrangement.spacedBy(12.dp), verticalAlignment = Alignment.CenterVertically) {
            BotFace(bot.shape, colors.named(bot.color), size = 44.dp, state = if (running) "working" else null)
            Column {
                val title = form.from?.let { pages.flowForm_from(form.title, it) } ?: form.title
                Say(title, size = LetterSizes.s16, weight = FontWeight.SemiBold)
                Say(if (recent) pages.flowForm_arrivedNow else pages.flowForm_arrived, size = LetterSizes.s13, color = colors.muted)
            }
        }
        if (rows.isNotEmpty()) {
            Column(
                Modifier.fillMaxWidth().background(colors.field, RoundedCornerShape(18.dp)).padding(14.dp),
                Arrangement.spacedBy(8.dp),
            ) {
                rows.forEach { answer ->
                    val long = answer.value.length > SHORT || '\n' in answer.value
                    val value = if (answer.kind == "day") onDay(answer.value) else answer.value
                    if (long) {
                        Column {
                            Say(answer.label, size = LetterSizes.s13, color = colors.muted)
                            Say(value, weight = FontWeight.Medium)
                        }
                    } else {
                        Row(horizontalArrangement = Arrangement.spacedBy(12.dp)) {
                            Say(answer.label, Modifier.weight(1f).alignByBaseline(), LetterSizes.s13, colors.muted)
                            Say(
                                value,
                                Modifier.weight(1f).alignByBaseline(),
                                weight = FontWeight.Medium,
                                align = TextAlign.End,
                            )
                        }
                    }
                }
            }
        }
        val began = if (running) "${pages.flowForm_began(bot.name)} " else ""
        Say("$began${pages.flowForm_read}", size = LetterSizes.s13, color = colors.muted)
    }
}
