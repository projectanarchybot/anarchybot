// What a test does to the app and to its server by other ways than the screen. `port` says where the
// server is, as `adb reverse` brings it to the device, and `code` the way in.
package anarchy.app

import anarchy.app.notify.Alive
import anarchy.shared.contract.Command
import android.content.Intent
import android.os.ParcelFileDescriptor
import android.os.SystemClock
import androidx.test.platform.app.InstrumentationRegistry
import androidx.test.uiautomator.UiDevice
import kotlinx.serialization.json.JsonObject
import org.junit.Assert.assertTrue
import java.io.File

const val PATIENCE_MS = 30_000L
const val SHOWN_MS = 10_000L
const val LOOK_MS = 100L

/** A call takes longer to be made than a screen to be drawn: the server starts the voice. */
const val VOICE_MS = 60_000L

abstract class Reaching {
    protected val instrumentation = InstrumentationRegistry.getInstrumentation()
    protected val arguments = InstrumentationRegistry.getArguments()
    protected val context = instrumentation.targetContext
    protected val graph = context.graph
    protected val device = UiDevice.getInstance(instrumentation)
    protected val port = requireNotNull(arguments.getString("port")) { "give the port of the server" }.toInt()
    protected val code get() = requireNotNull(arguments.getString("code")) { "give the code" }
    protected val words get() = graph.words()
    protected val state get() = graph.session?.state?.value
    protected val view get() = graph.call?.view?.value

    protected fun shell(command: String) =
        ParcelFileDescriptor.AutoCloseInputStream(instrumentation.uiAutomation.executeShellCommand(command)).use {
            it.readBytes().decodeToString()
        }

    protected fun outputs() = File(arguments.getString("additionalTestOutputDir") ?: context.filesDir.path).apply { mkdirs() }

    /** Not asked of Compose: with the app out of sight, its wait for a still screen has no end. */
    protected fun until(
        otherwise: String,
        holds: () -> Boolean,
    ) = within(PATIENCE_MS, otherwise, holds)

    protected fun within(
        patience: Long,
        otherwise: String,
        holds: () -> Boolean,
    ) {
        val end = SystemClock.uptimeMillis() + patience
        while (!holds()) {
            assertTrue(otherwise, SystemClock.uptimeMillis() < end)
            SystemClock.sleep(LOOK_MS)
        }
    }

    /** The link kept while the app is not seen, so that notices are the way. */
    protected fun keepOpen(on: Boolean) =
        instrumentation.runOnMainSync {
            graph.choices.keepOpen(on)
            if (on) Alive.start(context) else Alive.stop(context)
        }

    protected fun leaveTheScreen() {
        device.pressHome()
        // The screen takes its time to leave, and a request seen on it makes no notice.
        until("the app is still in front") { !graph.visible }
    }

    /** Back to the screen that was there, not to a second one over it, or to the place said. */
    protected fun comeBack(place: String? = null) =
        context.startActivity(
            Intent(context, MainActivity::class.java)
                .addFlags(Intent.FLAG_ACTIVITY_NEW_TASK or Intent.FLAG_ACTIVITY_SINGLE_TOP)
                .putExtra(EXTRA_PLACE, place),
        )

    protected fun elsewhere(deed: OtherDevice.() -> Unit) = OtherDevice(requireNotNull(graph.session).server).use(deed)

    protected fun voiceOn() {
        elsewhere { tell(VOICE_ON) }
        try {
            within(VOICE_MS, "the voice did not come on") { state?.workspace?.calls == true }
        } catch (never: AssertionError) {
            var stands = ""
            elsewhere { stands = tell(Command("voice", JsonObject(emptyMap()))).toString() }
            throw AssertionError("${never.message}: link ${state?.link}, the server says $stands", never)
        }
    }

    private fun bot(name: String) =
        state
            ?.workspace
            ?.agents
            ?.find { it.name == name }
            ?.id

    /** Made as the person would, and waited for. */
    protected fun makeBot(
        name: String,
        does: String,
        shape: String,
        color: String,
    ): String {
        graph.tell { addBot(name, does, shape, color) {} }
        until("the bot was not made") { bot(name) != null }
        return requireNotNull(bot(name))
    }

    protected fun begin(
        bots: List<String>,
        first: String,
    ): String {
        var made: String? = null
        graph.tell { made = create(bots, first) }
        until("the conversation was not begun") { made != null }
        return requireNotNull(made)
    }

    protected fun listening() = within(VOICE_MS, "the call is not listening: ${view?.talk?.state}") { view?.talk?.state == "listening" }

    /** However it ended: no call is left, and nothing holds the microphone. */
    protected fun microphoneClosed() {
        until("the call did not end") { graph.call == null }
        until("the microphone was left open") { !Voice.held(context) }
    }
}
