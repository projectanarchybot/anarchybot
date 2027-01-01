// The scrolling of the list of conversations of a team with many bots and channels.
package anarchy.benchmark

import android.os.SystemClock
import androidx.benchmark.macro.CompilationMode
import androidx.benchmark.macro.FrameTimingMetric
import androidx.benchmark.macro.junit4.MacrobenchmarkRule
import androidx.test.ext.junit.runners.AndroidJUnit4
import androidx.test.platform.app.InstrumentationRegistry
import androidx.test.uiautomator.By
import androidx.test.uiautomator.Direction
import androidx.test.uiautomator.UiDevice
import androidx.test.uiautomator.Until
import org.junit.Rule
import org.junit.Test
import org.junit.runner.RunWith
import java.util.regex.Pattern

private const val CROWD = 30
private const val TIMES = 7
private const val FLINGS = 3
private const val MARGIN = 5
private const val ARRIVING_MS = 15_000L
private const val SHOWN_MS = 20_000L

private fun argument(name: String) = requireNotNull(InstrumentationRegistry.getArguments().getString(name)) { "give $name" }

/** Comes into the server of this measure and fills it. What the app had of another server goes first. */
private fun UiDevice.comeInToACrowd() {
    executeShellCommand("pm clear $APP")
    val where = "--es origin http://127.0.0.1:${argument("crowdPort")} --es code ${argument("crowdCode")}"
    executeShellCommand("am start -n $APP/anarchy.app.ComeByCode $where --ei crowd $CROWD")
    find("ask")
    SystemClock.sleep(ARRIVING_MS)
}

/** By the tab, whose name is that of the language of the device. */
private fun UiDevice.openChats() {
    val tab = By.text(Pattern.compile("Chats|Conversas"))
    requireNotNull(wait(Until.findObject(tab), SHOWN_MS)) { "no way to the conversations" }.click()
    find("contacts")
}

@RunWith(AndroidJUnit4::class)
class Contacts {
    @get:Rule
    val rule = MacrobenchmarkRule()

    @Test
    fun aCrowdedList() {
        var ready = false
        try {
            rule.measureRepeated(
                packageName = APP,
                metrics = listOf(FrameTimingMetric()),
                compilationMode = CompilationMode.Partial(),
                iterations = TIMES,
                setupBlock = {
                    if (!ready) {
                        device.comeInToACrowd()
                        ready = true
                    }
                    killProcess()
                    startActivityAndWait()
                    device.openChats()
                },
            ) {
                val list = device.find("contacts")
                list.setGestureMargin(device.displayWidth / MARGIN)
                repeat(FLINGS) { list.fling(Direction.DOWN) }
                repeat(FLINGS) { list.fling(Direction.UP) }
            }
        } finally {
            // The measures after this one come into their own server again.
            UiDevice.getInstance(InstrumentationRegistry.getInstrumentation()).executeShellCommand("pm clear $APP")
        }
    }
}
