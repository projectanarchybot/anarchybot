// Where the ring and the balls of the opening are at each instant, as web/src/opening/motion.ts works it out.
package anarchy.shared.look

import anarchy.shared.generated.Dot
import anarchy.shared.generated.MarkDots
import anarchy.shared.generated.OpeningValues
import androidx.compose.animation.core.CubicBezierEasing
import kotlin.math.PI
import kotlin.math.atan2
import kotlin.math.cos
import kotlin.math.hypot
import kotlin.math.ln
import kotlin.math.max
import kotlin.math.pow
import kotlin.math.sin

class Circle(
    val x: Float,
    val y: Float,
    val r: Float,
)

/** The mark in the middle of a screen: the empty ring by its outer edge, how thick it is, and the balls. */
class PlacedMark(
    val ring: Circle,
    val line: Float,
    val balls: List<Circle>,
    val colors: List<String>,
)

/** The radius of the ring, how thick its line is and where each ball is. */
class Scene(
    val radius: Float,
    val line: Float,
    val balls: List<Circle>,
)

private val ease = OpeningValues.curve.let { CubicBezierEasing(it[0], it[1], it[2], it[3]) }

/** At the side the opening shows it, on a screen of `width` by `height` pixels, `density` of them to a dp. */
fun placedMark(
    width: Float,
    height: Float,
    density: Float,
): PlacedMark {
    val unit = OpeningValues.SIDE * density / MARK_GRID
    val middle = MARK_EDGE + MARK_GRID / 2

    fun placed(
        dot: Dot,
        radius: Float,
    ) = Circle(width / 2 + (dot.x - middle) * unit, height / 2 + (dot.y - middle) * unit, radius * unit)

    val empty = MarkDots.single { it.stroke > 0f }
    val full = MarkDots.filter { it.stroke <= 0f }
    return PlacedMark(
        placed(empty, empty.radius + empty.stroke / 2),
        empty.stroke * unit,
        full.map { placed(it, it.radius) },
        full.map { it.color },
    )
}

/** How far the ring has to grow so that no corner of the screen is left inside it. */
fun reach(
    ring: Circle,
    width: Float,
    height: Float,
): Float = hypot(max(ring.x, width - ring.x), max(ring.y, height - ring.y)) * OpeningValues.BEYOND

/** The scene `time` of the way through, from 0 to 1, with the ring going as far as `far`. */
fun PlacedMark.scene(
    far: Float,
    density: Float,
    time: Float,
): Scene {
    // The radius is multiplied, not added: the ring seems to grow the same from beginning to end.
    val radius = ring.r * (far / ring.r).pow(ease.transform(time))
    val thinned = line * (1 - (radius - ring.r) / (far - ring.r) * OpeningValues.THINNING)
    return Scene(
        radius,
        max(thinned, OpeningValues.THINNEST * density),
        balls.mapIndexed { index, ball ->
            val gap = ring.r * OpeningValues.KEPT
            val distance = hypot(ball.x - ring.x, ball.y - ring.y)
            val from = atan2(ball.y - ring.y, ball.x - ring.x)
            // A ball stays still until the ring reaches it.
            val met = max(ring.r, distance - ball.r - gap)
            val turned = (ln(radius / met) / OpeningValues.TURNED).coerceIn(0f, 1f)
            val aim = OpeningValues.aims[index] * PI.toFloat() / 180
            val angle = from + (aim - from) * turned * (2 - turned)
            val away = max(distance, radius + ball.r + gap)
            Circle(ring.x + cos(angle) * away, ring.y + sin(angle) * away, ball.r)
        },
    )
}
