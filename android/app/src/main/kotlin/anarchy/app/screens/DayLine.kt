// The line of today on the page of routines (web/src/routines/DayLine.svelte): each bot at its hour,
// what went in blue, and the pill of now.
package anarchy.app.screens

import anarchy.app.ui.Say
import anarchy.app.ui.timeOf
import anarchy.shared.contract.Routine
import anarchy.shared.generated.LetterSizes
import anarchy.shared.glance.longDay
import anarchy.shared.look.BotFace
import anarchy.shared.look.LocalColors
import anarchy.shared.look.LocalWords
import anarchy.shared.look.named
import anarchy.shared.look.pageWords
import anarchy.shared.state.TeamState
import anarchy.shared.things.Placed
import anarchy.shared.things.arrange
import anarchy.shared.things.todayOf
import androidx.compose.foundation.background
import androidx.compose.foundation.horizontalScroll
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.BoxWithConstraints
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.offset
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import java.time.Instant
import java.time.ZoneId

private val SLOT_WIDTH = 144.dp
private val PILL_WIDTH = 56.dp
private val LINE_FROM = 20.dp
private const val MINUTE_MS = 60_000L

@Composable
internal fun DayLine(
    state: TeamState,
    routines: List<Routine>,
) {
    val colors = LocalColors.current
    val w = LocalWords.current
    val pages = pageWords()
    val now = rememberNow(MINUTE_MS)
    val time = Instant.ofEpochMilli(now).atZone(ZoneId.systemDefault())
    val minutes = time.hour * 60 + time.minute
    Column(
        Modifier.fillMaxWidth().background(colors.field, RoundedCornerShape(26.dp)).padding(18.dp),
        Arrangement.spacedBy(6.dp),
    ) {
        Row(Modifier.fillMaxWidth(), Arrangement.spacedBy(8.dp), Alignment.CenterVertically) {
            Say(pages.routinesPage_today, Modifier.weight(1f), LetterSizes.s16, weight = FontWeight.SemiBold)
            Say(w.longDay(time.toLocalDate()), size = LetterSizes.s13, color = colors.muted)
        }
        BoxWithConstraints(Modifier.fillMaxWidth().semantics { contentDescription = pages.routinesPage_dayLine }) {
            val day = arrange(todayOf(routines, now), minutes, maxWidth.value)
            val here = day.x(minutes).dp
            val (above, below) = day.placed.partition { it.above }
            Column(Modifier.horizontalScroll(rememberScrollState()).width(day.width.dp), Arrangement.spacedBy(4.dp)) {
                Side(state, above, day.width.dp, true)
                Box(Modifier.fillMaxWidth().heightIn(min = 26.dp), Alignment.CenterStart) {
                    Stretch(day.width.dp, colors.line)
                    Stretch(here, colors.blue)
                    Box(
                        Modifier
                            .offset(x = here - PILL_WIDTH / 2)
                            .width(PILL_WIDTH)
                            .heightIn(min = 26.dp)
                            .background(colors.blue, CircleShape),
                        Alignment.Center,
                    ) {
                        Say(
                            timeOf(now),
                            size = LetterSizes.s13,
                            color = colors.onStrong,
                            weight = FontWeight.SemiBold,
                            lines = 1,
                            fitted = true,
                        )
                    }
                }
                Side(state, below, day.width.dp, false)
            }
        }
    }
}

/** The line from its start to `end`. */
@Composable
private fun Stretch(
    end: Dp,
    color: Color,
) = Box(
    Modifier
        .offset(x = LINE_FROM)
        .width((end - LINE_FROM).coerceAtLeast(0.dp))
        .height(4.dp)
        .background(color, CircleShape),
)

/** The bots of one side of the line: the name farther from it above, nearer below. */
@Composable
private fun Side(
    state: TeamState,
    placed: List<Placed>,
    width: Dp,
    above: Boolean,
) {
    val colors = LocalColors.current
    Box(Modifier.width(width).heightIn(min = 92.dp), if (above) Alignment.BottomStart else Alignment.TopStart) {
        placed.forEach { (one, x, _) ->
            val bot = state.agent(one.agentId)
            val face = @Composable { BotFace(bot.shape, colors.named(bot.color), size = 48.dp, state = one.state) }
            val name = @Composable {
                Say(
                    one.name,
                    size = LetterSizes.s13,
                    weight = FontWeight.Medium,
                    lines = 1,
                    align = TextAlign.Center,
                )
            }
            Column(
                Modifier.offset(x = x.dp - SLOT_WIDTH / 2).width(SLOT_WIDTH).semantics(mergeDescendants = true) {},
                Arrangement.spacedBy(4.dp),
                Alignment.CenterHorizontally,
            ) {
                if (above) name()
                face()
                if (!above) name()
                Say("%d:%02d".format(one.minutes / 60, one.minutes % 60), size = LetterSizes.s12, color = colors.muted)
            }
        }
    }
}
