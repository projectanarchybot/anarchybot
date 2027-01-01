// What a walk through the screens of an app does with what is on them. One server and one
// installation, so it is one walk in order. `port` and `behind` say where the server is: `adb
// reverse` brings it to the port `behind` of the device, and a wall stands between.
package anarchy.testing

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
import androidx.compose.ui.test.isDialog
import androidx.compose.ui.test.isEnabled
import androidx.compose.ui.test.isRoot
import androidx.compose.ui.test.junit4.android.ComposeNotIdleException
import androidx.compose.ui.test.junit4.v2.createEmptyComposeRule
import androidx.compose.ui.test.onFirst
import androidx.compose.ui.test.onLast
import androidx.compose.ui.test.performClick
import androidx.compose.ui.test.printToLog
import androidx.test.platform.app.InstrumentationRegistry
import org.junit.After
import org.junit.Assert.assertTrue
import org.junit.Rule

abstract class Walk(
    /** Before the name of each argument of the server of this walk: `port` or, with one, `pagesPort`. */
    private val of: String = "",
) {
    @get:Rule
    val compose = createEmptyComposeRule()

    protected val instrumentation = InstrumentationRegistry.getInstrumentation()
    protected val context = instrumentation.targetContext
    protected val port = argument("port").toInt()
    protected val wall = Wall(port, argument("behind").toInt())

    protected fun argument(name: String) = anarchy.testing.argument(if (of.isEmpty()) name else of + name.replaceFirstChar(Char::titlecase))

    @After
    fun after() {
        shell("settings put system font_scale 1.0")
        wall.shut()
    }

    /**
     * With the app in sight: what a screen itself launched goes on only while Compose is asked, so
     * what comes of it is waited for here and not by [until]. A screen that a slow machine is still
     * drawing has not answered yet, which is not the same as a no.
     */
    protected fun waitOnScreen(
        otherwise: String,
        holds: () -> Boolean,
    ) {
        try {
            compose.waitUntil(PATIENCE_MS) {
                try {
                    holds()
                } catch (busy: ComposeNotIdleException) {
                    false
                }
            }
        } catch (never: ComposeTimeoutException) {
            stuck()
            compose.onAllNodes(isRoot()).printToLog("stuck")
            throw AssertionError(otherwise, never)
        }
    }

    /** Between two screens there may be none for a moment. */
    protected fun await(matcher: SemanticsMatcher) =
        waitOnScreen("never ${matcher.description}") {
            compose.onAllNodes(matcher).fetchSemanticsNodes(atLeastOneRootRequired = false).isNotEmpty()
        }

    protected fun awaitGone(matcher: SemanticsMatcher) =
        waitOnScreen("still ${matcher.description}") { compose.onAllNodes(matcher).fetchSemanticsNodes().isEmpty() }

    protected fun node(matcher: SemanticsMatcher) = compose.onAllNodes(matcher).also { await(matcher) }.onFirst()

    /**
     * A button is off until what it needs was read, and pressing it then does nothing. One that the
     * keyboard or the size of the letters is still moving slips from under the finger.
     */
    protected fun tap(matcher: SemanticsMatcher) {
        val button = node(matcher and isEnabled())
        var before: Rect? = null
        waitOnScreen("never still: ${matcher.description}") {
            // A list that the answer of the server redraws has none of its rows for a moment.
            val shown = compose.onAllNodes(matcher and isEnabled()).fetchSemanticsNodes(atLeastOneRootRequired = false)
            val now = shown.firstOrNull()?.boundsInRoot
            val still = now != null && now == before
            before = now
            if (!still) SystemClock.sleep(LOOK_MS)
            still
        }
        button.performClick()
    }

    protected fun tag(name: String) = hasTestTag(name)

    protected fun keepScreen(name: String) {
        compose.waitForIdle()
        val sheets = compose.onAllNodes(isDialog())
        val over = sheets.fetchSemanticsNodes().isNotEmpty()
        // It waits for the window to be drawn.
        val image = (if (over) sheets else compose.onAllNodes(isRoot())).onLast().captureToImage()
        // A sheet is a window of its own, shown over what it covers only by the whole screen.
        keep(name, if (over) instrumentation.uiAutomation.takeScreenshot() else image.asAndroidBitmap())
    }

    /** Whatever can be touched says what it is, by its words or by a label. */
    protected fun everythingIsNamed() {
        compose.onAllNodes(hasClickAction()).fetchSemanticsNodes().forEach {
            val words = it.config.getOrNull(SemanticsProperties.Text).orEmpty()
            val labels = it.config.getOrNull(SemanticsProperties.ContentDescription).orEmpty()
            assertTrue("something to touch without a name: ${it.config}", words.isNotEmpty() || labels.isNotEmpty())
        }
    }
}
