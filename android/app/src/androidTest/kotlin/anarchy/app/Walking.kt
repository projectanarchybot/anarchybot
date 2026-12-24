// The hands and eyes of a walk through the app on an emulator, against the real server with the
// imitated engine, with a wall between them that can be shut: `behind` is the port of the device
// where `adb reverse` brings the server.
package anarchy.app

import android.graphics.Bitmap
import android.os.SystemClock
import androidx.compose.ui.geometry.Rect
import androidx.compose.ui.graphics.asAndroidBitmap
import androidx.compose.ui.semantics.SemanticsProperties
import androidx.compose.ui.semantics.getOrNull
import androidx.compose.ui.test.ComposeTimeoutException
import androidx.compose.ui.test.SemanticsMatcher
import androidx.compose.ui.test.captureToImage
import androidx.compose.ui.test.hasClickAction
import androidx.compose.ui.test.hasContentDescription
import androidx.compose.ui.test.hasTestTag
import androidx.compose.ui.test.hasText
import androidx.compose.ui.test.isEnabled
import androidx.compose.ui.test.isRoot
import androidx.compose.ui.test.junit4.v2.createEmptyComposeRule
import androidx.compose.ui.test.onFirst
import androidx.compose.ui.test.onRoot
import androidx.compose.ui.test.performClick
import androidx.compose.ui.test.performTextInput
import androidx.compose.ui.test.printToLog
import org.junit.After
import org.junit.Assert.assertTrue
import org.junit.Rule
import java.io.File

abstract class Walking : Reaching() {
    @get:Rule
    val compose = createEmptyComposeRule()

    protected val wall = Wall(port, requireNotNull(arguments.getString("behind")) { "give the port behind the wall" }.toInt())

    @After
    fun after() {
        shell("settings put system font_scale 1.0")
        wall.shut()
    }

    protected fun await(matcher: SemanticsMatcher) {
        try {
            compose.waitUntil(PATIENCE_MS) { compose.onAllNodes(matcher).fetchSemanticsNodes().isNotEmpty() }
        } catch (never: ComposeTimeoutException) {
            // What was on screen instead, which is gone by the time the run is over.
            device.takeScreenshot(File(outputs(), "stuck.png"))
            compose.onAllNodes(isRoot()).printToLog("stuck")
            throw AssertionError("never ${matcher.description}", never)
        }
    }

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

    /** By the arrow on the screen: the back of the system first closes the keyboard, when there is one. */
    protected fun goBack() = tap(hasContentDescription(words.back))

    protected fun tag(name: String) = hasTestTag(name)

    protected fun say(text: String) {
        node(tag("ask")).performTextInput(text)
        tap(tag("send"))
    }

    /** Light and dark, beside which the pictures of the web at the same width are looked at. */
    protected fun picture(name: String) {
        val folder = outputs()
        for (theme in listOf("light", "dark")) {
            instrumentation.runOnMainSync { graph.choices.theme(theme) }
            compose.waitForIdle()
            val image = compose.onRoot().captureToImage().asAndroidBitmap()
            File(folder, "$name-$theme.png").outputStream().use { image.compress(Bitmap.CompressFormat.PNG, 100, it) }
        }
    }

    /** Whatever can be touched says what it is, by its words or by a label. */
    protected fun everythingIsNamed() {
        compose.onAllNodes(hasClickAction()).fetchSemanticsNodes().forEach {
            val words = it.config.getOrNull(SemanticsProperties.Text).orEmpty()
            val labels = it.config.getOrNull(SemanticsProperties.ContentDescription).orEmpty()
            assertTrue("something to touch without a name: ${it.config}", words.isNotEmpty() || labels.isNotEmpty())
        }
    }

    /** Types the address and the code of the server on the screen of coming in. */
    protected fun typeTheWayIn() {
        node(tag("address")).performTextInput("http://127.0.0.1:$port")
        node(tag("code")).performTextInput(code)
        tap(hasText(words.enter_button))
    }
}
