package anarchy.shared

import anarchy.shared.contract.Message
import anarchy.shared.state.greetedIn
import org.junit.Assert.assertEquals
import org.junit.Test

class GreetedTest {
    private val oi = Message("oi", text = "bom dia")

    // Buttons under an answer still being written, or after what was no greeting, would be noise.
    @Test
    fun onlyAShortMessageThatWasAnsweredMayBeAGreeting() {
        val answer = Message("ola", agentId = "nina", text = "Bom dia!")

        assertEquals("oi", greetedIn(listOf(oi, answer)))
        assertEquals(null, greetedIn(listOf(oi)))
        assertEquals(null, greetedIn(listOf(oi, answer.copy(open = true))))
        assertEquals(null, greetedIn(listOf(oi.copy(text = "bom dia, me lembra de pagar a conta de luz"), answer)))
        assertEquals(null, greetedIn(listOf(answer, oi)))
    }
}
