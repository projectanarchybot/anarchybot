// With the screen off, a server that does not answer is not knocked on every few seconds.
package anarchy.shared

import anarchy.shared.link.waitFor
import anarchy.shared.state.Holds
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Test

class RestingTest {
    @Test
    fun theFirstTriesAreAsQuickWhoeverHoldsTheLink() {
        assertEquals(300L, waitFor(failures = 0, resting = false, chance = 0.0))
        assertEquals(300L, waitFor(failures = 0, resting = true, chance = 0.0))
    }

    @Test
    fun aServerThatStaysAwayIsTriedEveryFewMinutesWhileResting() {
        assertEquals(10_000L, waitFor(failures = 40, resting = false, chance = 0.0))
        assertEquals(300_000L, waitFor(failures = 40, resting = true, chance = 0.0))
        assertEquals(210_000L, waitFor(failures = 40, resting = true, chance = 1.0))
    }

    @Test
    fun theLinkRestsOnlyWhileNothingButTheKeptConnectionHoldsIt() {
        val holds = Holds(CoroutineScope(Dispatchers.Unconfined), {}, {})
        val kept = holds.hold(idle = true)
        assertTrue(holds.resting)
        val screen = holds.hold()
        assertFalse(holds.resting)
        screen()
        assertTrue(holds.resting)
        kept()
        assertFalse(holds.any)
    }
}
