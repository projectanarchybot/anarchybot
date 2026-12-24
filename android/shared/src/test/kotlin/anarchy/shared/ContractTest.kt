// Every name the app sends or reads is one the server has. It fails when a side changes without the other.
package anarchy.shared

import anarchy.shared.contract.COMMANDS_SENT
import anarchy.shared.contract.EVENTS_READ
import org.junit.Assert.assertEquals
import org.junit.Test
import java.io.File

class ContractTest {
    private val wire = File(System.getProperty("repository"), "crates/server/src/wire.rs").readText()

    private fun body(name: String) = wire.substringAfter(" enum $name").substringAfter("{\n").substringBefore("\n}")

    /** The variants of an enum of `wire.rs`, as they are named on the wire. */
    private fun variants(name: String): Set<String> {
        val body = body(name)
        return Regex("(?m)^    ([A-Z]\\w*)").findAll(body).map { it.groupValues[1].replaceFirstChar(Char::lowercase) }.toSet()
    }

    @Test
    fun theServerHasEveryCommandTheAppSends() {
        // Those of a call are apart, each with its name written.
        val ofCalls = Regex("rename = \"(\\w+)\"").findAll(body("CallCommand")).map { it.groupValues[1] }
        assertEquals(emptyList<String>(), COMMANDS_SENT - variants("Command") - ofCalls.toSet())
    }

    @Test
    fun theServerStillSaysEveryEventTheAppReads() {
        // What is told of a call has a shape of its own, apart from the others.
        val talking = File(System.getProperty("repository"), "crates/server/src/talking.rs").readText()
        val call = if ("rename = \"call\"" in talking) setOf("call") else emptySet()
        assertEquals(emptyList<String>(), EVENTS_READ - (variants("Notice") + variants("Change") + call))
    }
}
