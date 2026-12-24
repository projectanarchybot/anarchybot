// Every name the app sends or reads is one the server has. It fails when a side changes without the other.
package anarchy.shared

import anarchy.shared.contract.COMMANDS_SENT
import anarchy.shared.contract.EVENTS_READ
import org.junit.Assert.assertEquals
import org.junit.Test
import java.io.File

class ContractTest {
    private val wire = File(System.getProperty("repository"), "crates/server/src/wire.rs").readText()

    /** The variants of an enum of the server, as they are named on the wire. */
    private fun variants(
        name: String,
        source: String = wire,
    ): Set<String> {
        val body = source.substringAfter(" enum $name").substringAfter("{\n").substringBefore("\n}")
        return Regex("(?m)^    ([A-Z]\\w*)").findAll(body).map { it.groupValues[1].replaceFirstChar(Char::lowercase) }.toSet()
    }

    @Test
    fun theServerHasEveryCommandTheAppSends() {
        // Some are kept apart, each with its subject, and read as one.
        val team = File(System.getProperty("repository"), "crates/server/src/team_care.rs").readText()
        val known = variants("Command") + variants("CareCommand") + variants("TeamCareCommand", team)
        assertEquals(emptyList<String>(), COMMANDS_SENT - known)
    }

    @Test
    fun theServerStillSaysEveryEventTheAppReads() {
        // What is told of a call has a shape of its own, apart from the others.
        val talking = File(System.getProperty("repository"), "crates/server/src/talking.rs").readText()
        val call = if ("rename = \"call\"" in talking) setOf("call") else emptySet()
        assertEquals(emptyList<String>(), EVENTS_READ - (variants("Notice") + variants("Change") + call))
    }
}
