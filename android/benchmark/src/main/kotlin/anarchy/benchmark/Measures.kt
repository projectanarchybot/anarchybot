// Cold start and the scrolling of a long conversation, and the profile that makes both faster.
package anarchy.benchmark

import androidx.benchmark.macro.CompilationMode
import androidx.benchmark.macro.FrameTimingMetric
import androidx.benchmark.macro.StartupMode
import androidx.benchmark.macro.StartupTimingMetric
import androidx.benchmark.macro.junit4.BaselineProfileRule
import androidx.benchmark.macro.junit4.MacrobenchmarkRule
import androidx.test.ext.junit.runners.AndroidJUnit4
import androidx.test.uiautomator.Direction
import org.junit.Rule
import org.junit.Test
import org.junit.runner.RunWith

private const val TIMES = 7
private const val FLINGS = 4
private const val MARGIN = 5

@RunWith(AndroidJUnit4::class)
class Startup {
    @get:Rule
    val rule = MacrobenchmarkRule()

    @Test
    fun cold() {
        var ready = false
        rule.measureRepeated(
            packageName = APP,
            metrics = listOf(StartupTimingMetric()),
            compilationMode = CompilationMode.Partial(),
            startupMode = StartupMode.COLD,
            iterations = TIMES,
            setupBlock = {
                if (!ready) {
                    startActivityAndWait()
                    device.comeIn()
                    ready = true
                    killProcess()
                }
                pressHome()
            },
        ) { startActivityAndWait() }
    }
}

@RunWith(AndroidJUnit4::class)
class Scroll {
    @get:Rule
    val rule = MacrobenchmarkRule()

    @Test
    fun aLongConversation() {
        var ready = false
        rule.measureRepeated(
            packageName = APP,
            metrics = listOf(FrameTimingMetric()),
            compilationMode = CompilationMode.Partial(),
            iterations = TIMES,
            setupBlock = {
                startActivityAndWait()
                if (!ready) {
                    device.comeIn()
                    device.fillAConversation()
                    ready = true
                }
                device.find("ask")
            },
        ) {
            val messages = device.find("messages")
            messages.setGestureMargin(device.displayWidth / MARGIN)
            repeat(FLINGS) { messages.fling(Direction.UP) }
            repeat(FLINGS) { messages.fling(Direction.DOWN) }
        }
    }
}

/** The classes and methods the start and a conversation use, compiled before the first opening. */
@RunWith(AndroidJUnit4::class)
class Profile {
    @get:Rule
    val rule = BaselineProfileRule()

    @Test
    fun startAndTalk() {
        rule.collect(packageName = APP, includeInStartupProfile = true) {
            pressHome()
            startActivityAndWait()
            device.comeIn()
            device.find("ask")
        }
    }
}
