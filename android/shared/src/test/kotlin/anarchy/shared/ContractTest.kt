// Every name the app sends or reads is one the server has. It fails when a side changes without the other.
package anarchy.shared

import anarchy.shared.contract.COMMANDS_SENT
import anarchy.shared.contract.EVENTS_READ
import org.junit.Assert.assertEquals
import org.junit.Test
import java.io.File

class ContractTest {
    private val wire = File(System.getProperty("repository"), "crates/server/src/wire.rs").readText()

    /** The variants of an enum of `wire.rs`, as they are named on the wire. */
    private fun variants(name: String): Set<String> {
        val body = wire.substringAfter(" enum $name").substringAfter("{\n").substringBefore("\n}")
        return Regex("(?m)^    ([A-Z]\\w*)").findAll(body).map { it.groupValues[1].replaceFirstChar(Char::lowercase) }.toSet()
    }

    @Test
    fun theServerHasEveryCommandTheAppSends() {
        assertEquals(emptyList<String>(), COMMANDS_SENT - variants("Command"))
    }

    @Test
    fun theServerStillSaysEveryEventTheAppReads() {
        assertEquals(emptyList<String>(), EVENTS_READ - (variants("Notice") + variants("Change")))
    }
}
