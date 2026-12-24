// The way of the balls of the opening, on screens of several shapes.
package anarchy.shared

import anarchy.shared.look.Circle
import anarchy.shared.look.placedMark
import anarchy.shared.look.reach
import anarchy.shared.look.scene
import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Test
import kotlin.math.hypot

private const val STEPS = 720

/** Width and height in pixels, and how many of them there are to a dp. */
private val SCREENS =
    listOf(
        Triple(720f, 1280f, 2f),
        Triple(1080f, 2400f, 2.625f),
        Triple(2400f, 1080f, 2.625f),
        Triple(1600f, 2560f, 2f),
    )

private fun apart(
    a: Circle,
    b: Circle,
) = hypot(a.x - b.x, a.y - b.y)

class OpeningTest {
    private fun eachScreen(check: (width: Float, height: Float, density: Float) -> Unit) =
        SCREENS.forEach { (width, height, density) -> check(width, height, density) }

    @Test
    fun startsAsTheLogo() =
        eachScreen { width, height, density ->
            val mark = placedMark(width, height, density)
            val first = mark.scene(reach(mark.ring, width, height), density, 0f)
            assertEquals(mark.ring.r, first.radius, 0.01f)
            assertEquals(mark.line, first.line, 0.01f)
            mark.balls.zip(first.balls).forEach { (home, ball) -> assertTrue(apart(home, ball) < 0.01f) }
        }

    @Test
    fun noBallTouchesAnotherNorTheRing() =
        eachScreen { width, height, density ->
            val mark = placedMark(width, height, density)
            val far = reach(mark.ring, width, height)
            for (step in 0..STEPS) {
                val now = mark.scene(far, density, step / STEPS.toFloat())
                now.balls.forEachIndexed { i, ball ->
                    assertTrue("ball $i and the ring at $step", apart(ball, mark.ring) - now.radius > ball.r)
                    now.balls.drop(i + 1).forEach { assertTrue("ball $i and another at $step", apart(ball, it) > ball.r + it.r) }
                }
            }
        }

    @Test
    fun endsWithTheWholeScreenInsideTheRingAndEveryBallOut() =
        eachScreen { width, height, density ->
            val mark = placedMark(width, height, density)
            val last = mark.scene(reach(mark.ring, width, height), density, 1f)
            for (x in listOf(0f, width)) {
                for (y in listOf(0f, height)) {
                    assertTrue(apart(Circle(x, y, 0f), mark.ring) < last.radius - last.line)
                }
            }
            last.balls.forEach {
                assertTrue("a ball at ${it.x}, ${it.y}", it.x < -it.r || it.x > width + it.r || it.y < -it.r || it.y > height + it.r)
            }
        }

    @Test
    fun aBallIsStillUntilTheRingReachesIt() =
        eachScreen { width, height, density ->
            val mark = placedMark(width, height, density)
            val far = reach(mark.ring, width, height)
            var pushed = 0
            for (step in 0..STEPS) {
                val now = mark.scene(far, density, step / STEPS.toFloat())
                mark.balls.zip(now.balls).forEach { (home, ball) ->
                    // Not reached yet: further from the ring than it is ever kept.
                    if (apart(home, mark.ring) - now.radius > home.r * 1.2f) assertTrue(apart(home, ball) < 0.01f) else pushed++
                }
            }
            assertTrue(pushed > 0)
        }
}
