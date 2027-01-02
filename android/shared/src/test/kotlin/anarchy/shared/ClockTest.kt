// A time zone as people call the clock (web/src/settings/general/zone.ts).
package anarchy.shared

import anarchy.shared.things.clockName
import org.junit.Assert.assertEquals
import org.junit.Test

class ClockTest {
    // Catches the row of the time zone saying "Horário Padrão de Brasília" where the web says "Brasília".
    @Test
    fun `the name of a zone is said without saying it is one`() {
        assertEquals("Brasília", clockName("Horário Padrão de Brasília"))
        assertEquals("Brasília", clockName("Horário de Brasília"))
        assertEquals("Pacífico", clockName("Horário do Pacífico"))
        assertEquals("Brasilia", clockName("Brasilia Standard Time"))
        assertEquals("Central Europe", clockName("Central Europe Time"))
        assertEquals("UTC", clockName("UTC"))
    }
}
