// Every name the app sends or reads is one the server has. It fails when a side changes without the other.
package anarchy.shared

import anarchy.shared.contract.COMMANDS_SENT
import anarchy.shared.contract.EVENTS_READ
import org.junit.Assert.assertEquals
import org.junit.Test
import java.io.File

class ContractTest {
    private fun source(name: String) = File(System.getProperty("repository"), "crates/server/src/$name").readText()

    /** `wire.rs`, and the file whose commands it takes in as its own. */
    private val wire = source("wire.rs") + source("team_care.rs")

    /** The variants of an enum of `wire.rs`, as they are named on the wire. */
    private fun variants(name: String): Set<String> {
        val body = wire.substringAfter(" enum $name").substringAfter("{\n").substringBefore("\n}")
        return Regex("(?m)^    ([A-Z]\\w*)").findAll(body).map { it.groupValues[1].replaceFirstChar(Char::lowercase) }.toSet()
    }

    @Test
    fun theServerHasEveryCommandTheAppSends() {
        assertEquals(emptyList<String>(), COMMANDS_SENT - (variants("Command") + variants("TeamCareCommand")))
    }

    @Test
    fun theServerStillSaysEveryEventTheAppReads() {
        assertEquals(emptyList<String>(), EVENTS_READ - (variants("Notice") + variants("Change")))
    }
}
