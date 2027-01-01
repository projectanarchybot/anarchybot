// Cold start, its opening and the scrolling of a long conversation, and the profile that makes them faster.
package anarchy.benchmark

import android.os.SystemClock
import androidx.benchmark.macro.CompilationMode
import androidx.benchmark.macro.ExperimentalMetricApi
import androidx.benchmark.macro.FrameTimingMetric
import androidx.benchmark.macro.MacrobenchmarkScope
import androidx.benchmark.macro.Metric
import androidx.benchmark.macro.StartupMode
import androidx.benchmark.macro.StartupTimingMetric
import androidx.benchmark.macro.TraceSectionMetric
import androidx.benchmark.macro.junit4.BaselineProfileRule
import androidx.benchmark.macro.junit4.MacrobenchmarkRule
import androidx.test.ext.junit.runners.AndroidJUnit4
import androidx.test.platform.app.InstrumentationRegistry
import androidx.test.uiautomator.Direction
import androidx.test.uiautomator.UiDevice
import org.junit.Rule
import org.junit.Test
import org.junit.runner.RunWith

private const val TIMES = 7

/** Fewer: each fills the screen many times over, and takes most of a minute on a machine of GitHub. */
private const val ROLLS = 5
private const val FLINGS = 4
private const val MARGIN = 5
private const val SETTLE_MS = 1_000L
private const val NO_FRAMES = "no expect/actual slices"
private const val ANIMATORS = "settings put global animator_duration_scale"

/**
 * Starts out of nothing of an app already entered. `before` runs ahead of each, `after` once it is on screen.
 */
private fun MacrobenchmarkRule.coldStarts(
    metrics: List<Metric>,
    before: MacrobenchmarkScope.() -> Unit = {},
    after: MacrobenchmarkScope.() -> Unit = {},
) {
    var ready = false
    measureRepeated(
        packageName = APP,
        metrics = metrics,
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
            before()
            pressHome()
        },
    ) {
        startActivityAndWait()
        after()
    }
}

@RunWith(AndroidJUnit4::class)
class Startup {
    @get:Rule
    val rule = MacrobenchmarkRule()

    @Test
    fun cold() = rule.coldStarts(listOf(StartupTimingMetric()))
}

/**
 * Flings the list of a screen `first` one way and then back. `once` readies what every turn finds there,
 * `open` leaves the screen with the list on it.
 */
private fun MacrobenchmarkRule.rolls(
    list: String,
    first: Direction,
    once: UiDevice.() -> Unit,
    open: UiDevice.() -> Unit,
) {
    var ready = false
    measureRepeated(
        packageName = APP,
        metrics = listOf(FrameTimingMetric()),
        compilationMode = CompilationMode.Partial(),
        iterations = ROLLS,
        setupBlock = {
            startActivityAndWait()
            if (!ready) {
                device.comeIn()
                device.once()
                ready = true
            }
            device.open()
        },
    ) {
        val rolled = device.find(list)
        rolled.setGestureMargin(device.displayWidth / MARGIN)
        repeat(FLINGS) { rolled.fling(first) }
        repeat(FLINGS) { rolled.fling(Direction.reverse(first)) }
    }
}

@RunWith(AndroidJUnit4::class)
class Scroll {
    @get:Rule
    val rule = MacrobenchmarkRule()

    @Test
    fun aLongConversation() = rule.rolls("messages", Direction.UP, { fillAConversation() }) { find("ask") }

    /** Every service of the store: their marks come from the server, and none may cost a frame. */
    @Test
    fun theStore() = rule.rolls("shop", Direction.DOWN, {}) { openTheServices() }
}

/** From the first screen being ready to the whole of it seen, out of the logo, and the frames of the start. */
@OptIn(ExperimentalMetricApi::class)
@RunWith(AndroidJUnit4::class)
class Opening {
    @get:Rule
    val rule = MacrobenchmarkRule()

    @Test
    fun cold() =
        try {
            measure()
        } catch (lost: IllegalStateException) {
            // The emulator loses the frames of a whole trace at times, which is no slowness of the app.
            if (NO_FRAMES !in lost.message.orEmpty()) throw lost
            measure()
        } finally {
            UiDevice.getInstance(InstrumentationRegistry.getInstrumentation()).executeShellCommand("$ANIMATORS 0")
        }

    private fun measure() =
        rule.coldStarts(
            listOf(TraceSectionMetric("opening"), FrameTimingMetric()),
            // The emulator of the run plays no animation, which would leave no way to measure.
            before = { device.executeShellCommand("$ANIMATORS 1") },
            // The way of the ring is nothing to wait for on the screen: it is given its time, and more.
            after = { SystemClock.sleep(SETTLE_MS) },
        )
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
