// The person somewhere else: a link of its own to the same server, with the same proof of entry.
package anarchy.app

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
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.buildJsonObject
import kotlinx.serialization.json.put
import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import java.time.ZoneId
import java.util.concurrent.CopyOnWriteArrayList
import java.util.concurrent.CountDownLatch
import java.util.concurrent.TimeUnit

private const val ANSWER_SECONDS = 20L

/** Turns the voice of the server on, for which the app has no screen. */
val VOICE_ON = Command("voiceInstall", buildJsonObject { put("english", false) })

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

class OtherDevice(
    server: Server,
) : AutoCloseable {
    private val scope = CoroutineScope(Dispatchers.Default.limitedParallelism(1))
    private val link = Link(Door("other-test"), server, scope, Silent, NothingWaits, ZoneId.systemDefault().id)

    init {
        scope.launch { link.start() }
    }

    /** Waits for each to be answered, none refused, and gives what came with each answer. */
    fun tell(vararg commands: Command): List<JsonObject> {
        val done = CountDownLatch(commands.size)
        val answers = CopyOnWriteArrayList<Frame.Reply>()
        scope.launch {
            commands.forEach {
                link.tell(it) { reply ->
                    answers += reply
                    done.countDown()
                }
            }
        }
        assertTrue("the server did not answer the other device", done.await(ANSWER_SECONDS, TimeUnit.SECONDS))
        assertEquals(emptyList<String>(), answers.filter { it.error != null }.map { "${it.reason}: ${it.error}" })
        return answers.map { it.body }
    }

    override fun close() {
        scope.launch {
            link.stop()
            scope.cancel()
        }
    }
}
