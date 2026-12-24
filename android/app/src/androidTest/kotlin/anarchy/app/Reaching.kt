// What a test does to this app and to its server by other ways than the screen. `port` says where
// the server is, as `adb reverse` brings it to the device.
package anarchy.app

import anarchy.app.notify.Alive
import anarchy.shared.contract.Command
import anarchy.testing.OtherDevice
import anarchy.testing.VOICE_ON
import anarchy.testing.argument
import anarchy.testing.until
import android.content.Intent
import androidx.test.platform.app.InstrumentationRegistry
import androidx.test.uiautomator.UiDevice
import kotlinx.serialization.json.JsonObject

const val SHOWN_MS = 10_000L

/** A call takes longer to be made than a screen to be drawn: the server starts the voice. */
const val VOICE_MS = 60_000L

interface Reaching {
    private val instrumentation get() = InstrumentationRegistry.getInstrumentation()
    private val context get() = instrumentation.targetContext
    val graph get() = context.graph
    val device: UiDevice get() = UiDevice.getInstance(instrumentation)
    val words get() = graph.words()
    val state get() = graph.session?.state?.value
    val view get() = graph.call?.view?.value
    val address get() = "http://127.0.0.1:${argument("port")}"

    /** The link kept while the app is not seen, so that notices are the way. */
    fun keepOpen(on: Boolean) =
        instrumentation.runOnMainSync {
            graph.choices.keepOpen(on)
            if (on) Alive.start(context) else Alive.stop(context)
        }

    fun leaveTheScreen() {
        device.pressHome()
        // The screen takes its time to leave, and a request seen on it makes no notice.
        until("the app is still in front") { !graph.visible }
    }

    /** As the launcher, a notice or another app do, over the screen that is there. */
    fun arrive(how: Intent.() -> Unit) =
        context.startActivity(
            Intent(context, MainActivity::class.java)
                .addFlags(Intent.FLAG_ACTIVITY_NEW_TASK or Intent.FLAG_ACTIVITY_SINGLE_TOP)
                .apply(how),
        )

    /** Back to the screen that was there, not to a second one over it, or to the place said. */
    fun comeBack(place: String? = null) = arrive { place?.let { putExtra(EXTRA_PLACE, it) } }

    fun elsewhere(deed: OtherDevice.() -> Unit) = OtherDevice(requireNotNull(graph.session).server).use(deed)

    fun voiceOn() {
        elsewhere { tell(VOICE_ON) }
        try {
            until("the voice did not come on", VOICE_MS) { state?.workspace?.calls == true }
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
    fun makeBot(
        name: String,
        does: String,
        shape: String,
        color: String,
    ): String {
        graph.tell { addBot(name, does, shape, color) {} }
        until("the bot was not made") { bot(name) != null }
        return requireNotNull(bot(name))
    }

    fun begin(
        bots: List<String>,
        first: String,
    ): String {
        var made: String? = null
        graph.tell { made = create(bots, first) }
        until("the conversation was not begun") { made != null }
        return requireNotNull(made)
    }

    fun listening() = until("the call is not listening: ${view?.talk?.state}", VOICE_MS) { view?.talk?.state == "listening" }

    /** However it ended: no call is left, and nothing holds the microphone. */
    fun microphoneClosed() {
        until("the call did not end") { graph.call == null }
        until("the microphone was left open") { !Voice.held(context) }
    }
}
