// What is drawn rather than written: done or not, on or off, how much of a thing, and a voice.
package anarchy.watch.ui

import anarchy.shared.generated.Icons
import anarchy.shared.look.Icon
import androidx.compose.animation.core.RepeatMode
import androidx.compose.animation.core.animateFloat
import androidx.compose.animation.core.infiniteRepeatable
import androidx.compose.animation.core.rememberInfiniteTransition
import androidx.compose.animation.core.tween
import androidx.compose.foundation.Canvas
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ColumnScope
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.offset
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.StrokeCap
import androidx.compose.ui.graphics.drawscope.Stroke
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp

private val WAVE = listOf(10, 20, 32, 16, 28, 34, 18, 26, 12)

/** The circle of a task: full and ticked when done. */
@Composable
fun Check(
    done: Boolean,
    label: String,
) {
    val look =
        if (done) {
            Modifier.background(Colors.green, CircleShape)
        } else {
            Modifier.background(Black, CircleShape).border(2.dp, Colors.outline, CircleShape)
        }
    Box(Modifier.size(26.dp).then(look).semantics { contentDescription = label }, contentAlignment = Alignment.Center) {
        if (done) Icon(Icons.check, Color.White, size = 15.dp)
    }
}

@Composable
fun Switch(on: Boolean) {
    Box(Modifier.size(38.dp, 24.dp).background(if (on) Colors.blue else Colors.outline, RoundedCornerShape(12.dp))) {
        Box(Modifier.offset(x = if (on) 17.dp else 3.dp, y = 3.dp).size(18.dp).background(Color.White, CircleShape))
    }
}

/** How much of a whole, with what it is of in the middle. */
@Composable
fun Ring(
    part: Float,
    tone: Color,
    size: Dp = 132.dp,
    content: @Composable ColumnScope.() -> Unit,
) {
    Box(Modifier.size(size), contentAlignment = Alignment.Center) {
        Canvas(Modifier.size(size)) {
            val width = 11.dp.toPx()
            val inset = 8.dp.toPx()
            val box = Size(this.size.width - inset * 2, this.size.height - inset * 2)
            val from = Offset(inset, inset)
            drawArc(Colors.field, 0f, 360f, false, from, box, style = Stroke(width))
            drawArc(tone, -90f, 360f * part.coerceIn(0f, 1f), false, from, box, style = Stroke(width, cap = StrokeCap.Round))
        }
        Column(horizontalAlignment = Alignment.CenterHorizontally, content = content)
    }
}

/** A voice: still, or rising and falling while something is heard. */
@Composable
fun Wave(moving: Boolean = true) {
    // A still one asks for no frames.
    val part = if (moving) swell() else 1f
    Row(Modifier.height(34.dp), horizontalArrangement = Arrangement.spacedBy(5.dp), verticalAlignment = Alignment.CenterVertically) {
        WAVE.forEachIndexed { at, high ->
            val now = if (at % 2 == 0) high * part else high.toFloat()
            Box(Modifier.width(5.dp).height(now.dp).background(Colors.violet, RoundedCornerShape(3.dp)))
        }
    }
}

@Composable
private fun swell(): Float {
    val clock = rememberInfiniteTransition(label = "voice")
    val part by clock.animateFloat(1f, 0.4f, infiniteRepeatable(tween(450), RepeatMode.Reverse), label = "swell")
    return part
}
