package anarchy.shared

import anarchy.shared.state.whenAway
import kotlinx.coroutines.delay
import kotlinx.coroutines.flow.flow
import kotlinx.coroutines.runBlocking
import org.junit.Assert.assertEquals
import org.junit.Test

private const val AFTER_MS = 200L

class AwayTest {
    @Test
    fun `said once for a long absence and never for a short loss of signal`() =
        runBlocking {
            var said = 0
            flow {
                // Lost and found again at once.
                emit(false)
                delay(AFTER_MS / 10)
                emit(true)
                delay(AFTER_MS * 2)
                // Gone, with the link trying again meanwhile.
                emit(false)
                delay(AFTER_MS * 2)
                emit(false)
                delay(AFTER_MS * 2)
                emit(true)
            }.whenAway(AFTER_MS) { said += 1 }
            assertEquals(1, said)
        }
}
