// An app of another number than the real server's: it says which of the two has to be updated, signs
// nobody out and keeps what was written until the two understand each other. ANARCHY_ORIGIN and
// ANARCHY_CODE say where the server is.
package anarchy.shared

import anarchy.shared.link.Address
import anarchy.shared.link.Door
import anarchy.shared.link.Entry
import anarchy.shared.link.LinkState
import anarchy.shared.link.Numbers
import anarchy.shared.link.Server
import anarchy.shared.link.addressOf
import anarchy.shared.state.Session
import anarchy.shared.state.TeamState
import anarchy.shared.state.newId
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.ExperimentalCoroutinesApi
import kotlinx.coroutines.SupervisorJob
import kotlinx.coroutines.cancel
import kotlinx.coroutines.delay
import kotlinx.coroutines.flow.first
import kotlinx.coroutines.runBlocking
import kotlinx.coroutines.withContext
import kotlinx.coroutines.withTimeout
import org.junit.After
import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Test

private const val PATIENCE_MS = 30_000L
private val ANSWERS = setOf(202, 409)

@OptIn(ExperimentalCoroutinesApi::class)
class VersionsServerTest {
    private val one = Dispatchers.Default.limitedParallelism(1)
    private val scope = CoroutineScope(SupervisorJob() + one)
    private val address = addressOf(requireNotNull(System.getenv("ANARCHY_ORIGIN")) { "set ANARCHY_ORIGIN" }) as Address.Good
    private val code = requireNotNull(System.getenv("ANARCHY_CODE")) { "set ANARCHY_CODE" }
    private val door = Door("anarchy-android (Android; test)")
    private val memory = Memory()
    private val server: Server by lazy { (door.enter(address, code) as Entry.In).server }

    @After
    fun end() = scope.cancel()

    private suspend fun started(numbers: Numbers = Numbers()): Session =
        withContext(one) { Session(door, server, memory, scope, "America/Sao_Paulo", numbers = numbers).apply { start() } }

    private suspend fun Session.until(holds: (TeamState) -> Boolean): TeamState = withTimeout(PATIENCE_MS) { state.first(holds) }

    /** What is written while the two are apart stays, and goes once they are not. */
    private suspend fun keepsWhatWasWritten(apart: Session) {
        withContext(one) {
            apart.send(newId(), "echo guardado")
            assertEquals(listOf("send"), memory.all().map { it.type }.filter { it == "send" })
            apart.stop()
        }
        val together = started()
        together.until { it.link == LinkState.Online }
        withTimeout(PATIENCE_MS) {
            while (withContext(one) { memory.all().any { it.type == "send" } }) delay(100)
        }
        withContext(one) { together.stop() }
    }

    @Test
    fun anAppTooOldSaysSoAndKeepsWhatWasWritten(): Unit =
        runBlocking {
            val old = started(Numbers(speaks = 0, least = 0))
            old.until { it.link == LinkState.AppTooOld }
            keepsWhatWasWritten(old)
        }

    @Test
    fun aServerTooOldIsSaidAndMayBeAskedToUpdate(): Unit =
        runBlocking {
            val ahead = started(Numbers(speaks = 2, least = 2))
            ahead.until { it.link is LinkState.ServerTooOld }
            // Taken, or not now because it is busy with its own look: either way the server heard it.
            assertTrue(ahead.askUpdate() in ANSWERS)
            keepsWhatWasWritten(ahead)
        }
}
