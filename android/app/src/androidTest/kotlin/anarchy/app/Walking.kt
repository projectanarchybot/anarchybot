// What every walk on an emulator does: finding, touching, taking pictures and asking that whatever can
// be touched has a name. `port` and `code` say where the server is; `adb reverse` brings it to the port
// `behind` of the device.
package anarchy.app

import anarchy.shared.look.pageWordsOf
import android.Manifest
import android.graphics.Bitmap
import android.os.ParcelFileDescriptor
import android.os.SystemClock
import androidx.compose.ui.geometry.Rect
import androidx.compose.ui.graphics.asAndroidBitmap
import androidx.compose.ui.semantics.SemanticsActions
import androidx.compose.ui.semantics.SemanticsProperties
import androidx.compose.ui.semantics.getOrNull
import androidx.compose.ui.test.ComposeTimeoutException
import androidx.compose.ui.test.SemanticsMatcher
import androidx.compose.ui.test.captureToImage
import androidx.compose.ui.test.hasClickAction
import androidx.compose.ui.test.hasContentDescription
import androidx.compose.ui.test.hasTestTag
import androidx.compose.ui.test.hasText
import androidx.compose.ui.test.isDialog
import androidx.compose.ui.test.isEnabled
import androidx.compose.ui.test.isRoot
import androidx.compose.ui.test.junit4.v2.createEmptyComposeRule
import androidx.compose.ui.test.onFirst
import androidx.compose.ui.test.onLast
import androidx.compose.ui.test.performClick
import androidx.compose.ui.test.performScrollTo
import androidx.compose.ui.test.performSemanticsAction
import androidx.compose.ui.test.performTextInput
import androidx.compose.ui.test.printToLog
import androidx.test.platform.app.InstrumentationRegistry
import androidx.test.rule.GrantPermissionRule
import androidx.test.uiautomator.UiDevice
import org.junit.After
import org.junit.Assert.assertTrue
import org.junit.Rule
import java.io.File

private const val PATIENCE_MS = 30_000L
private const val LOOK_MS = 100L
internal const val PIN = "1234"

abstract class Walking(
    /** What the arguments of the server are called: `port`, `behind` and `code`, or with a prefix. */
    private val of: String = "",
) {
    @get:Rule
    val compose = createEmptyComposeRule()

    @get:Rule
    val notices: GrantPermissionRule =
        GrantPermissionRule.grant(Manifest.permission.POST_NOTIFICATIONS)

    protected val instrumentation = InstrumentationRegistry.getInstrumentation()
    protected val arguments = InstrumentationRegistry.getArguments()
    protected val context = instrumentation.targetContext
    protected val graph = context.graph
    protected val device = UiDevice.getInstance(instrumentation)
    protected val port = argument("port").toInt()
    protected val wall = Wall(port, argument("behind").toInt())
    protected val words get() = graph.words()

    protected val pages get() = pageWordsOf(graph.language())

    /** One of the arguments of the server of this walk: `port` or, with a prefix, `pagesPort`. */
    protected fun argument(name: String): String {
        val full = if (of.isEmpty()) name else of + name.replaceFirstChar(Char::titlecase)
        return requireNotNull(arguments.getString(full)) { "give $full" }
    }

    /** Types the address of the server of this walk and its code, on the screen that asks for them. */
    protected fun enter() {
        node(tag("address")).performTextInput("http://127.0.0.1:$port")
        node(tag("code")).performTextInput(argument("code"))
        press(hasText(words.enter_button))
    }

    /** From the form of a new bot: names it, picks its look and makes it. */
    protected fun makeBot() {
        node(tag("botName")).performTextInput("Nina")
        node(tag("botDoes")).performTextInput("Ajuda no dia a dia")
        node(tag("shape-arch")).performScrollTo().performClick()
        node(tag("color-orange")).performScrollTo().performClick()
    }

    @After
    fun after() {
        shell("locksettings clear --old $PIN")
        shell("settings put system font_scale 1.0")
        wall.shut()
    }

    protected fun shell(command: String) =
        ParcelFileDescriptor.AutoCloseInputStream(instrumentation.uiAutomation.executeShellCommand(command)).use {
            it.readBytes().decodeToString()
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

    protected fun outputs() = File(arguments.getString("additionalTestOutputDir") ?: context.filesDir.path).apply { mkdirs() }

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

    /**
     * Pressed as a screen reader does, for a button just typed or scrolled to: the keyboard may still
     * be coming or changing, and a finger aimed at the button lands on what moves into its place.
     */
    protected fun press(matcher: SemanticsMatcher) {
        node(matcher and isEnabled()).performSemanticsAction(SemanticsActions.OnClick)
    }

    /** By the arrow on the screen: the back of the system first closes the keyboard, when there is one. */
    protected fun goBack() = tap(hasContentDescription(words.back))

    protected fun tag(name: String) = hasTestTag(name)

    protected fun say(text: String) {
        node(tag("ask")).performTextInput(text)
        press(tag("send"))
    }

    /** Light and dark, beside which the pictures of the web at the same width are looked at. */
    protected fun picture(name: String) {
        val folder = outputs()
        for (theme in listOf("light", "dark")) {
            instrumentation.runOnMainSync { graph.choices.theme(theme) }
            compose.waitForIdle()
            val file = File(folder, "$name-$theme.png")
            val sheets = compose.onAllNodes(isDialog())
            val over = sheets.fetchSemanticsNodes().isNotEmpty()
            // It waits for the window to be drawn.
            val image = (if (over) sheets else compose.onAllNodes(isRoot())).onLast().captureToImage()
            // A sheet is a window of its own, shown over what it covers only by the whole screen.
            if (over) {
                device.takeScreenshot(file)
            } else {
                file.outputStream().use { image.asAndroidBitmap().compress(Bitmap.CompressFormat.PNG, 100, it) }
            }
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

    /** A button of a form or a sheet that may be below what shows of it. */
    protected fun reach(matcher: SemanticsMatcher) {
        node(matcher).performScrollTo()
        press(matcher)
    }

    protected fun largeAndBack(name: String) {
        shell("settings put system font_scale 2.0")
        compose.waitForIdle()
        picture("$name-letras-grandes")
        shell("settings put system font_scale 1.0")
        compose.waitForIdle()
    }
}
