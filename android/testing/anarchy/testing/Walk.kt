// What a walk through the screens of an app does with what is on them. One server and one
// installation, so it is one walk in order. `port` and `behind` say where the server is: `adb
// reverse` brings it to the port `behind` of the device, and a wall stands between.
package anarchy.testing

import android.graphics.Bitmap
import android.os.ParcelFileDescriptor
import android.os.SystemClock
import androidx.compose.ui.geometry.Rect
import androidx.compose.ui.graphics.asAndroidBitmap
import androidx.compose.ui.semantics.SemanticsProperties
import androidx.compose.ui.semantics.getOrNull
import androidx.compose.ui.test.ComposeTimeoutException
import androidx.compose.ui.test.SemanticsMatcher
import androidx.compose.ui.test.captureToImage
import androidx.compose.ui.test.hasClickAction
import androidx.compose.ui.test.hasTestTag
import androidx.compose.ui.test.isEnabled
import androidx.compose.ui.test.isRoot
import androidx.compose.ui.test.junit4.v2.createEmptyComposeRule
import androidx.compose.ui.test.onFirst
import androidx.compose.ui.test.onRoot
import androidx.compose.ui.test.performClick
import androidx.compose.ui.test.printToLog
import androidx.test.platform.app.InstrumentationRegistry
import org.junit.After
import org.junit.Assert.assertTrue
import org.junit.Rule
import java.io.File

private const val PATIENCE_MS = 30_000L
private const val LOOK_MS = 100L

abstract class Walk {
    @get:Rule
    val compose = createEmptyComposeRule()

    protected val instrumentation = InstrumentationRegistry.getInstrumentation()
    protected val arguments = InstrumentationRegistry.getArguments()
    protected val context = instrumentation.targetContext
    protected val port = argument("port").toInt()
    protected val wall = Wall(port, argument("behind").toInt())

    protected fun argument(name: String) = requireNotNull(arguments.getString(name)) { "give the argument $name" }

    @After
    fun after() {
        shell("settings put system font_scale 1.0")
        wall.shut()
    }

    protected fun shell(command: String) =
        ParcelFileDescriptor.AutoCloseInputStream(instrumentation.uiAutomation.executeShellCommand(command)).use {
            it.readBytes().decodeToString()
        }

    /** What was on screen when the walk gave up, which is gone by the time the run is over. */
    private fun stuck() = keep("stuck", instrumentation.uiAutomation.takeScreenshot())

    /**
     * With the app in sight: what a screen itself launched goes on only while Compose is asked, so
     * what comes of it is waited for here and not by [until].
     */
    protected fun waitOnScreen(
        otherwise: String,
        holds: () -> Boolean,
    ) {
        try {
            compose.waitUntil(PATIENCE_MS, holds)
        } catch (never: ComposeTimeoutException) {
            stuck()
            compose.onAllNodes(isRoot()).printToLog("stuck")
            throw AssertionError(otherwise, never)
        }
    }

    protected fun await(matcher: SemanticsMatcher) =
        waitOnScreen("never ${matcher.description}") { compose.onAllNodes(matcher).fetchSemanticsNodes().isNotEmpty() }

    protected fun awaitGone(matcher: SemanticsMatcher) {
        compose.waitUntil(PATIENCE_MS) { compose.onAllNodes(matcher).fetchSemanticsNodes().isEmpty() }
    }

    protected fun node(matcher: SemanticsMatcher) = compose.onAllNodes(matcher).also { await(matcher) }.onFirst()

    /**
     * A button is off until what it needs was read, and pressing it then does nothing. One that the
     * keyboard or the size of the letters is still moving slips from under the finger.
     */
    protected fun tap(matcher: SemanticsMatcher) {
        val button = node(matcher and isEnabled())
        var before: Rect? = null
        compose.waitUntil(PATIENCE_MS) {
            val now = button.fetchSemanticsNode().boundsInRoot
            val still = now == before
            before = now
            if (!still) SystemClock.sleep(LOOK_MS)
            still
        }
        button.performClick()
    }

    protected fun tag(name: String) = hasTestTag(name)

    /** Kept with what the run brings back, to be looked at. */
    protected fun keep(
        name: String,
        image: Bitmap,
    ) {
        val folder = File(arguments.getString("additionalTestOutputDir") ?: context.filesDir.path).apply { mkdirs() }
        File(folder, "$name.png").outputStream().use { image.compress(Bitmap.CompressFormat.PNG, 100, it) }
    }

    protected fun keepScreen(name: String) {
        compose.waitForIdle()
        keep(name, compose.onRoot().captureToImage().asAndroidBitmap())
    }

    /** Whatever can be touched says what it is, by its words or by a label. */
    protected fun everythingIsNamed() {
        compose.onAllNodes(hasClickAction()).fetchSemanticsNodes().forEach {
            val words = it.config.getOrNull(SemanticsProperties.Text).orEmpty()
            val labels = it.config.getOrNull(SemanticsProperties.ContentDescription).orEmpty()
            assertTrue("something to touch without a name: ${it.config}", words.isNotEmpty() || labels.isNotEmpty())
        }
    }

    /** Not asked of Compose: with the app out of sight, its wait for a still screen has no end. */
    protected fun until(
        otherwise: String,
        holds: () -> Boolean,
    ) {
        val end = SystemClock.uptimeMillis() + PATIENCE_MS
        while (!holds()) {
            if (SystemClock.uptimeMillis() >= end) {
                stuck()
                throw AssertionError(otherwise)
            }
            SystemClock.sleep(LOOK_MS)
        }
    }
}
