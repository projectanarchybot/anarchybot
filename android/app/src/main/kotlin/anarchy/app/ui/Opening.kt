// The opening of the app, as web/src/opening has it: the logo the system showed stays where it was and, once the first
// screen has what it shows, its empty ring grows out of the screen, with the app inside at its real size and place.
// It takes no touch: what is under it answers while it plays.
package anarchy.app.ui

import anarchy.shared.generated.OpeningValues
import anarchy.shared.look.LocalColors
import anarchy.shared.look.PlacedMark
import anarchy.shared.look.named
import anarchy.shared.look.placedMark
import anarchy.shared.look.reach
import anarchy.shared.look.scene
import android.animation.ValueAnimator
import android.os.Build
import android.os.Trace
import androidx.compose.animation.core.Animatable
import androidx.compose.animation.core.CubicBezierEasing
import androidx.compose.animation.core.LinearEasing
import androidx.compose.animation.core.StartOffset
import androidx.compose.animation.core.animateFloat
import androidx.compose.animation.core.infiniteRepeatable
import androidx.compose.animation.core.keyframes
import androidx.compose.animation.core.rememberInfiniteTransition
import androidx.compose.animation.core.tween
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.State
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.runtime.withFrameNanos
import androidx.compose.ui.Modifier
import androidx.compose.ui.MotionDurationScale
import androidx.compose.ui.draw.drawWithCache
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Rect
import androidx.compose.ui.graphics.Path
import androidx.compose.ui.graphics.PathFillType
import androidx.compose.ui.graphics.drawscope.Stroke
import androidx.compose.ui.graphics.graphicsLayer
import androidx.compose.ui.platform.LocalDensity
import kotlinx.coroutines.withContext

/** What the benchmark measures: from the first screen being ready to the whole of it seen. */
private const val TRACE = "opening"

/** The easing CSS calls `ease-in-out`, which the balls of the web grow by. */
private val easeInOut = CubicBezierEasing(0.42f, 0f, 0.58f, 1f)

private object Unscaled : MotionDurationScale {
    override val scaleFactor = 1f
}

/** How much each ball has grown, one after the other from left to right, once the app takes long. */
@Composable
private fun beats(
    mark: PlacedMark,
    moving: Boolean,
): List<State<Float>> {
    if (!moving) return emptyList()
    val clock = rememberInfiniteTransition(label = TRACE)
    val turns = mark.balls.map { it.x }.sorted()
    return mark.balls.map { ball ->
        clock.animateFloat(
            1f,
            1f,
            infiniteRepeatable(
                keyframes {
                    durationMillis = OpeningValues.BEAT
                    1f at 0 using easeInOut
                    OpeningValues.GROWTH at OpeningValues.BEAT * 18 / 100 using easeInOut
                    1f at OpeningValues.BEAT * 36 / 100 using LinearEasing
                },
                initialStartOffset = StartOffset(OpeningValues.PATIENCE + turns.indexOf(ball.x) * OpeningValues.NEXT),
            ),
            label = "grow",
        )
    }
}

/**
 * Over the whole screen until it is over, when `done` is told. `ready` returns once there is something to show under
 * it. Without `moving`, which is how the person asks for less motion, the logo only gives place to the app.
 */
@Composable
fun Opening(
    ready: suspend () -> Unit,
    moving: Boolean = ValueAnimator.areAnimatorsEnabled(),
    done: () -> Unit,
) {
    val colors = LocalColors.current
    val time = remember { Animatable(0f) }
    val veil = remember { Animatable(1f) }
    var open by remember { mutableStateOf(false) }
    val density = LocalDensity.current.density
    // Where the balls are on the screen is only known as it is drawn; which grows after which is the same anywhere.
    val grown = beats(remember(density) { placedMark(0f, 0f, density) }, moving)

    LaunchedEffect(Unit) {
        ready()
        // The first screen is drawn under the logo before anything moves, or the way would start with a jump.
        repeat(2) { withFrameNanos {} }
        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.Q) Trace.beginAsyncSection(TRACE, 0)
        if (moving) {
            open = true
            time.animateTo(1f, tween(OpeningValues.DURATION, easing = LinearEasing))
        } else {
            // A fade is no motion, and still plays where the system plays no animation.
            withContext(Unscaled) { veil.animateTo(0f, tween(OpeningValues.FADE)) }
        }
        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.Q) Trace.endAsyncSection(TRACE, 0)
        done()
    }

    Spacer(
        Modifier.fillMaxSize().graphicsLayer { alpha = veil.value }.drawWithCache {
            // Worked out once for a size of the screen; each frame only reads where the way is.
            val mark = placedMark(size.width, size.height, density)
            val far = reach(mark.ring, size.width, size.height)
            val middle = Offset(mark.ring.x, mark.ring.y)
            val screen = Rect(Offset.Zero, size)
            val hole = Path().apply { fillType = PathFillType.EvenOdd }
            onDrawBehind {
                val scene = mark.scene(far, density, time.value)
                if (open) {
                    hole.rewind()
                    hole.addRect(screen)
                    hole.addOval(Rect(middle, scene.radius))
                    drawPath(hole, colors.window)
                } else {
                    drawRect(colors.window)
                }
                drawCircle(colors.ink, scene.radius - scene.line / 2, middle, style = Stroke(scene.line))
                // One that was growing goes back to its size as it leaves.
                val left = (1 - 4 * time.value).coerceAtLeast(0f)
                scene.balls.forEachIndexed { index, ball ->
                    val scale = 1 + ((grown.getOrNull(index)?.value ?: 1f) - 1) * left
                    drawCircle(colors.named(mark.colors[index]), ball.r * scale, Offset(ball.x, ball.y))
                }
            }
        },
    )
}
