// What a call costs, on an emulator with the debug build: from pressing to hearing, from the end of
// what was said to the first sound, and processor and memory during ten minutes of one. No screen is
// asked of Compose's test, which would stop what moves on it and measure less than a call costs.
package anarchy.app

import anarchy.shared.link.Address
import anarchy.shared.link.Entry
import anarchy.testing.argument
import anarchy.testing.outputs
import anarchy.testing.shell
import anarchy.testing.until
import android.Manifest
import android.os.Debug
import android.os.Process
import android.os.SystemClock
import androidx.test.core.app.ActivityScenario
import androidx.test.ext.junit.runners.AndroidJUnit4
import androidx.test.platform.app.InstrumentationRegistry
import androidx.test.rule.GrantPermissionRule
import androidx.test.uiautomator.By
import androidx.test.uiautomator.Until
import org.junit.Rule
import org.junit.Test
import org.junit.runner.RunWith
import java.io.File

private const val MINUTES = 10

/** Something is said this often, so that the call is at work and nobody is taken for gone. */
private const val TURN_MS = 30_000L
private const val SPOKEN_PATIENCE_MS = 20_000L
private const val SOON_MS = 10L

@RunWith(AndroidJUnit4::class)
class CallMeasures : Reaching {
    @get:Rule
    val permissions: GrantPermissionRule =
        GrantPermissionRule.grant(Manifest.permission.POST_NOTIFICATIONS, Manifest.permission.RECORD_AUDIO)

    private fun elapsed(since: Long) = SystemClock.elapsedRealtime() - since

    private fun comeIn() {
        val entry = graph.door().enter(Address.Good(address, ""), argument("code"))
        val server = (entry as Entry.In).server
        InstrumentationRegistry.getInstrumentation().runOnMainSync { graph.enter(server) }
        until("not in") { state?.workspace != null }
    }

    /** From the end of what was said until the bot is heard. */
    private fun answered(): Long {
        Voice.say()
        val said = SystemClock.elapsedRealtime()
        while ((graph.call?.spoken ?: 0f) <= 0f) {
            check(elapsed(said) < SPOKEN_PATIENCE_MS) { "the bot did not speak" }
            SystemClock.sleep(SOON_MS)
        }
        return elapsed(said)
    }

    @Test
    fun tenMinutesOfACall() {
        // The emulator is started with nothing moving, and a phone is not.
        shell("settings put global animator_duration_scale 1")
        graph.guarded = false
        graph.choices.language("pt")
        graph.ears = Voice::ear
        ActivityScenario.launch(MainActivity::class.java).use {
            comeIn()
            voiceOn()
            comeBack("#/conversa/${begin(listOf(makeBot("Lia", "Ajuda no dia a dia", "arch", "blue")), "echo oi")}")
            val button = requireNotNull(device.wait(Until.findObject(By.desc(words.call_phone)), SHOWN_MS)) { "no button to call" }
            val pressed = SystemClock.elapsedRealtime()
            button.click()
            listening()
            measure(elapsed(pressed))
            InstrumentationRegistry.getInstrumentation().runOnMainSync { graph.leave() }
            microphoneClosed()
        }
    }

    private fun measure(heard: Long) {
        val answers = mutableListOf<Long>()
        val memory = mutableListOf<Long>()
        val began = SystemClock.elapsedRealtime()
        val used = Process.getElapsedCpuTime()
        while (elapsed(began) < MINUTES * 60_000L) {
            val turn = SystemClock.elapsedRealtime()
            listening()
            answers += answered()
            SystemClock.sleep((TURN_MS - elapsed(turn)).coerceAtLeast(0))
            memory += Debug.getPss() / 1024
        }
        val processor = 100.0 * (Process.getElapsedCpuTime() - used) / elapsed(began)
        val report =
            """
            |### A call, on an emulator, debug build
            |- from pressing to listening: $heard ms
            |- from the end of what was said to the first sound: median ${answers.sorted()[answers.size / 2]} ms of ${answers.size} (the imitated voice waits 600 ms of silence first)
            |- processor over $MINUTES minutes: ${"%.1f".format(processor)}% of one core
            |- memory (PSS): median ${memory.sorted()[memory.size / 2]} MB, highest ${memory.max()} MB
            |
            """.trimMargin()
        File(outputs(), "calls-measures.md").writeText(report)
    }
}
