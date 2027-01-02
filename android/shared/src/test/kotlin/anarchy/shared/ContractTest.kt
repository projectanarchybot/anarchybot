// Every name the app sends or reads is one the server has. It fails when a side changes without the other.
package anarchy.shared

import anarchy.shared.contract.CALL_NEWS_READ
import anarchy.shared.contract.COMMANDS_SENT
import anarchy.shared.contract.EVENTS_READ
import org.junit.Assert.assertEquals
import org.junit.Test
import java.io.File

class ContractTest {
    /** `wire.rs`, and the file whose commands it takes in as its own. */
    private val wire = listOf("wire", "team_care", "shelf", "inside", "group", "ties").joinToString("") { source(it) }
    private val talking = source("talking")

    private fun source(name: String) = File(System.getProperty("repository"), "crates/server/src/$name.rs").readText()

    private fun body(
        name: String,
        source: String = wire,
    ) = Regex("enum $name\\b[^{]*\\{\n").split(source, limit = 2)[1].substringBefore("\n}")

    /** The variants of an enum, as they are named on the wire. */
    private fun variants(
        name: String,
        source: String = wire,
    ): Set<String> {
        val body = body(name, source)
        return Regex("(?m)^    ([A-Z]\\w*)").findAll(body).map { it.groupValues[1].replaceFirstChar(Char::lowercase) }.toSet()
    }

    @Test
    fun theServerHasEveryCommandTheAppSends() {
        // Some are kept apart, each with its subject, and those of a call, of a meeting and of the server with their names written.
        val written =
            listOf("CallCommand", "MeetingCommand", "GeneralCommand").flatMap { enum ->
                Regex("rename = \"(\\w+)\"").findAll(body(enum)).map { it.groupValues[1] }
            }
        val enums =
            listOf("Command", "CareCommand", "GeneralCommand", "TeamCareCommand", "FilesCommand", "AccountCommand") +
                listOf("InsideCommand", "GroupCommand", "TiesCommand")
        val known = enums.flatMap { variants(it) } + written
        assertEquals(emptyList<String>(), COMMANDS_SENT - known)
    }

    @Test
    fun theServerStillSaysEveryEventTheAppReads() {
        // What is told of a call has a shape of its own, apart from the others.
        val call = if ("rename = \"call\"" in talking) setOf("call") else emptySet()
        assertEquals(emptyList<String>(), EVENTS_READ - (variants("Notice") + variants("Change") + call))
        assertEquals(emptyList<String>(), CALL_NEWS_READ - variants("News", talking))
    }
}
