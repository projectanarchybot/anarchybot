// What the profile makes of the requests of a year (web/src/settings/sections/year.ts).
package anarchy.shared

import anarchy.shared.contract.BotYear
import anarchy.shared.things.byWeekday
import anarchy.shared.things.levels
import anarchy.shared.things.shares
import org.junit.Assert.assertEquals
import org.junit.Test

class YearTest {
    // Catches the requests of a day counted on another day of the week: 2027 begins on a Friday.
    @Test
    fun `summed by the day of the week, Sunday first`() {
        assertEquals(listOf(1, 0, 0, 0, 0, 5, 0), byWeekday(2027, listOf(2, 0, 1, 0, 0, 0, 0, 3)))
    }

    // Catches a day without requests drawn as used, and the most used not standing out.
    @Test
    fun `each day has one of four intensities`() {
        assertEquals(listOf(0, 1, 3, 2), levels(listOf(0, 1, 9, 5)))
        assertEquals(listOf(0, 0), levels(listOf(0, 0)))
    }

    // Catches shares of nothing where an engine tells no cost.
    @Test
    fun `shared by cost, and by requests where there is no cost`() {
        val bot = { requests: Int, spent: Double -> BotYear("b$requests", requests, spent) }
        assertEquals(listOf(75, 25), shares(listOf(bot(1, 3.0), bot(9, 1.0))).map { it.second })
        assertEquals(listOf(75, 25), shares(listOf(bot(1, 0.0), bot(3, 0.0))).map { it.second })
    }
}
