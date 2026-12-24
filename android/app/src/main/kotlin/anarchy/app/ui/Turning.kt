// The light that turns around what is working right now; only its rim shows (web/src/ui/Light.svelte).
package anarchy.app.ui

import anarchy.shared.generated.TurningStops
import androidx.compose.animation.core.LinearEasing
import androidx.compose.animation.core.animateFloat
import androidx.compose.animation.core.infiniteRepeatable
import androidx.compose.animation.core.rememberInfiniteTransition
import androidx.compose.animation.core.tween
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.BoxScope
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.draw.drawBehind
import androidx.compose.ui.draw.shadow
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.graphics.Brush
import androidx.compose.ui.graphics.drawscope.rotate
import androidx.compose.ui.unit.dp
import kotlin.math.hypot

private const val TURN_MS = 2_400
private const val WHOLE_TURN = 360f

/** A pill with the light around it. The turn is only drawn: nothing is measured or composed again. */
@Composable
fun Lit(
    modifier: Modifier = Modifier,
    content: @Composable BoxScope.() -> Unit,
) {
    val angle by rememberInfiniteTransition(label = "light").animateFloat(
        0f,
        WHOLE_TURN,
        infiniteRepeatable(tween(TURN_MS, easing = LinearEasing)),
        label = "turn",
    )
    val glow = TurningStops[TurningStops.size / 2].second
    Box(
        modifier
            .shadow(8.dp, CircleShape, ambientColor = glow, spotColor = glow)
            .clip(CircleShape)
            .drawBehind {
                val light = Brush.sweepGradient(*TurningStops, center = Offset(size.width / 2, size.height / 2))
                rotate(angle) { drawCircle(light, hypot(size.width, size.height) / 2) }
            }.padding(2.dp),
        content = content,
    )
}
