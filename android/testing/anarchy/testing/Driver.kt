// Another device of the person, to set the server as a walk needs it where the screens under test
// have no way to.
package anarchy.testing

import anarchy.shared.contract.Command
import anarchy.shared.contract.Frame
import anarchy.shared.link.Door
import anarchy.shared.link.Link
import anarchy.shared.link.LinkState
import anarchy.shared.link.Listener
import anarchy.shared.link.Outbox
import anarchy.shared.link.Server
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.cancel
import kotlinx.coroutines.launch
import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import java.util.Collections
import java.util.concurrent.CountDownLatch
import java.util.concurrent.TimeUnit

private const val WAIT_SECONDS = 20L

private object NothingWaits : Outbox {
    override fun all() = emptyList<Command>()

    override fun put(command: Command) = Unit

    override fun remove(command: Command) = Unit
}

private object Silent : Listener {
    override fun link(state: LinkState) = Unit

    override fun frame(frame: Frame) = Unit

    override fun taken(command: Command) = Unit

    override fun refused(
        command: Command,
        reason: String,
    ) = Unit
}

/** Gives the server each of the commands, and returns once it took them all. */
fun tellServer(
    server: Server,
    vararg commands: Command,
) {
    val scope = CoroutineScope(Dispatchers.Default.limitedParallelism(1))
    val done = CountDownLatch(commands.size)
    val refused = Collections.synchronizedList(mutableListOf<String>())
    val link = Link(Door("walk-test"), server, scope, Silent, NothingWaits, "UTC")
    scope.launch {
        link.start()
        commands.forEach { command ->
            link.tell(command) { reply ->
                if (reply.error != null) refused += "${command.type}: ${reply.reason}"
                done.countDown()
            }
        }
    }
    assertTrue("the server did not answer", done.await(WAIT_SECONDS, TimeUnit.SECONDS))
    scope.launch {
        link.stop()
        scope.cancel()
    }
    assertEquals(emptyList<String>(), refused.toList())
}
