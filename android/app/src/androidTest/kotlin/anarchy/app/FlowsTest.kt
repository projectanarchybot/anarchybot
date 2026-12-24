// The flows of the app on an emulator, against the real server with the imitated engine. One server
// and one installation, so it is one walk in order. `port` and `code` say where the server is;
// `adb reverse` brings it to the port `behind` of the device.
package anarchy.app

import anarchy.app.notify.Alive
import android.Manifest
import android.app.ActivityManager
import android.content.Intent
import android.graphics.Bitmap
import android.os.ParcelFileDescriptor
import android.os.SystemClock
import androidx.compose.ui.geometry.Rect
import androidx.compose.ui.graphics.asAndroidBitmap
import androidx.compose.ui.semantics.SemanticsProperties
import androidx.compose.ui.semantics.getOrNull
import androidx.compose.ui.test.ComposeTimeoutException
import androidx.compose.ui.test.SemanticsMatcher
import androidx.compose.ui.test.assertIsDisplayed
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
import androidx.compose.ui.test.performScrollTo
import androidx.compose.ui.test.performTextInput
import androidx.compose.ui.test.printToLog
import androidx.test.core.app.ActivityScenario
import androidx.test.ext.junit.runners.AndroidJUnit4
import androidx.test.platform.app.InstrumentationRegistry
import androidx.test.rule.GrantPermissionRule
import androidx.test.uiautomator.By
import androidx.test.uiautomator.UiDevice
import androidx.test.uiautomator.Until
import org.junit.After
import org.junit.Assert.assertTrue
import org.junit.Rule
import org.junit.Test
import org.junit.runner.RunWith
import java.io.File

private const val PATIENCE_MS = 30_000L
private const val SHOWN_MS = 10_000L
private const val LOOK_MS = 100L

@RunWith(AndroidJUnit4::class)
class FlowsTest {
    @get:Rule
    val compose = createEmptyComposeRule()

    @get:Rule
    val notices: GrantPermissionRule =
        GrantPermissionRule.grant(Manifest.permission.POST_NOTIFICATIONS, Manifest.permission.RECORD_AUDIO)

    private val instrumentation = InstrumentationRegistry.getInstrumentation()
    private val arguments = InstrumentationRegistry.getArguments()
    private val context = instrumentation.targetContext
    private val graph = context.graph
    private val device = UiDevice.getInstance(instrumentation)
    private val port = requireNotNull(arguments.getString("port")) { "give the port of the server" }.toInt()
    private val wall = Wall(port, requireNotNull(arguments.getString("behind")) { "give the port behind the wall" }.toInt())
    private val words get() = graph.words()

    @After
    fun after() {
        shell("settings put system font_scale 1.0")
        wall.shut()
    }

    private fun shell(command: String) =
        ParcelFileDescriptor.AutoCloseInputStream(instrumentation.uiAutomation.executeShellCommand(command)).use {
            it.readBytes().decodeToString()
        }

    private fun await(matcher: SemanticsMatcher) {
        try {
            compose.waitUntil(PATIENCE_MS) { compose.onAllNodes(matcher).fetchSemanticsNodes().isNotEmpty() }
        } catch (never: ComposeTimeoutException) {
            // What was on screen instead, which is gone by the time the run is over.
            device.takeScreenshot(File(outputs(), "stuck.png"))
            compose.onAllNodes(isRoot()).printToLog("stuck")
            throw AssertionError("never ${matcher.description}", never)
        }
    }

    private fun outputs() = File(arguments.getString("additionalTestOutputDir") ?: context.filesDir.path).apply { mkdirs() }

    private fun awaitGone(matcher: SemanticsMatcher) {
        compose.waitUntil(PATIENCE_MS) { compose.onAllNodes(matcher).fetchSemanticsNodes().isEmpty() }
    }

    private fun node(matcher: SemanticsMatcher) = compose.onAllNodes(matcher).also { await(matcher) }.onFirst()

    /**
     * A button is off until what it needs was read, and pressing it then does nothing. One that the
     * keyboard or the size of the letters is still moving slips from under the finger.
     */
    private fun tap(matcher: SemanticsMatcher) {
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
    private fun goBack() = tap(hasContentDescription(words.back))

    private fun tag(name: String) = hasTestTag(name)

    private fun say(text: String) {
        node(tag("ask")).performTextInput(text)
        tap(tag("send"))
    }

    /** Light and dark, beside which the pictures of the web at the same width are looked at. */
    private fun picture(name: String) {
        val folder = outputs()
        for (theme in listOf("light", "dark")) {
            instrumentation.runOnMainSync { graph.choices.theme(theme) }
            compose.waitForIdle()
            val image = compose.onRoot().captureToImage().asAndroidBitmap()
            File(folder, "$name-$theme.png").outputStream().use { image.compress(Bitmap.CompressFormat.PNG, 100, it) }
        }
    }

    /** Whatever can be touched says what it is, by its words or by a label. */
    private fun everythingIsNamed() {
        compose.onAllNodes(hasClickAction()).fetchSemanticsNodes().forEach {
            val words = it.config.getOrNull(SemanticsProperties.Text).orEmpty()
            val labels = it.config.getOrNull(SemanticsProperties.ContentDescription).orEmpty()
            assertTrue("something to touch without a name: ${it.config}", words.isNotEmpty() || labels.isNotEmpty())
        }
    }

    @Test
    fun aWalkThroughTheApp() {
        graph.guarded = false
        // The language of the pictures of the web, beside which these are looked at.
        graph.choices.language("pt")
        wall.open()
        ActivityScenario.launch(MainActivity::class.java).use {
            comingIn()
            makingABot()
            talking()
            stopping()
            answering()
            fallingAndComingBack()
            turning()
            largeLetters()
            answeringFromANotice()
            inTheCar()
            leaving()
        }
    }

    private fun comingIn() {
        await(hasText(words.enter_title))
        picture("entrar")
        everythingIsNamed()
        node(tag("address")).performTextInput("http://127.0.0.1:$port")
        node(tag("code")).performTextInput(requireNotNull(arguments.getString("code")) { "give the code" })
        tap(hasText(words.enter_button))
        await(hasText(words.app_noBots))
        picture("inicio-sem-bots")
    }

    private fun makingABot() {
        tap(hasText(words.createBot))
        node(tag("botName")).performTextInput("Nina")
        node(tag("botDoes")).performTextInput("Ajuda no dia a dia")
        node(tag("shape-arch")).performScrollTo().performClick()
        node(tag("color-orange")).performScrollTo().performClick()
        picture("novo-bot")
        everythingIsNamed()
        node(tag("createBot")).performScrollTo().performClick()
        await(tag("ask"))
    }

    private fun talking() {
        say("echo bom dia")
        await(hasText("bom dia"))
        picture("conversa")
        everythingIsNamed()
        goBack()
        await(tag("ask"))
        picture("inicio")
        everythingIsNamed()
        tap(hasText(words.apps["conversas"]!!))
        await(hasText(words.yourBots))
        picture("conversas")
        everythingIsNamed()
        tap(hasText(words.apps["apps"]!!))
        await(hasText(words.appsPage_work))
        picture("apps")
        tap(hasContentDescription(words.settings))
        await(hasText(words.app_leave))
        picture("configuracoes")
        everythingIsNamed()
        goBack()
        tap(hasText(words.apps["conversas"]!!))
        tap(hasText("Nina"))
        await(hasText("bom dia"))
    }

    private fun stopping() {
        say("slow")
        await(tag("stop"))
        picture("conversa-respondendo")
        tap(tag("stop"))
        awaitGone(tag("stop"))
    }

    private fun answering() {
        say("use bash make")
        await(tag("allow"))
        picture("conversa-pedido")
        everythingIsNamed()
        tap(tag("allow"))
        await(hasText("yes", substring = true))
    }

    private fun fallingAndComingBack() {
        wall.shut()
        await(tag("offline"))
        say("echo depois")
        await(hasText(words.app_queued))
        picture("conversa-sem-rede")
        wall.open()
        await(hasText("depois"))
        awaitGone(hasText(words.app_queued))
        // Said once, not twice.
        assertTrue(compose.onAllNodes(hasText("echo depois")).fetchSemanticsNodes().size == 1)
    }

    private fun turning() {
        node(tag("ask")).performTextInput("rascunho")
        device.setOrientationLeft()
        await(hasText("rascunho"))
        device.setOrientationNatural()
        await(hasText("rascunho"))
    }

    private fun largeLetters() {
        shell("settings put system font_scale 2.0")
        compose.waitForIdle()
        node(tag("send")).assertIsDisplayed()
        picture("conversa-letras-grandes")
        goBack()
        tap(hasText(words.apps["inicio"]!!))
        await(tag("ask"))
        picture("inicio-letras-grandes")
        node(tag("ask")).assertIsDisplayed()
        shell("settings put system font_scale 1.0")
    }

    private fun stillAsked() =
        graph.session
            ?.state
            ?.value
            ?.workspace
            ?.requests

    /** Not asked of Compose: with the app out of sight, its wait for a still screen has no end. */
    private fun until(
        otherwise: String,
        holds: () -> Boolean,
    ) {
        val end = SystemClock.uptimeMillis() + PATIENCE_MS
        while (!holds()) {
            assertTrue(otherwise, SystemClock.uptimeMillis() < end)
            SystemClock.sleep(LOOK_MS)
        }
    }

    /** The link kept while the app is not seen, so that notices are the way. */
    private fun keepOpen(on: Boolean) =
        instrumentation.runOnMainSync {
            graph.choices.keepOpen(on)
            if (on) Alive.start(context) else Alive.stop(context)
        }

    private fun leaveTheScreen() {
        device.pressHome()
        // The screen takes its time to leave, and a request seen on it makes no notice.
        until("the app is still in front") { !graph.visible }
    }

    /** Back to the screen that was there, not to a second one over it. */
    private fun comeBack() =
        context.startActivity(
            Intent(context, MainActivity::class.java)
                .addFlags(Intent.FLAG_ACTIVITY_NEW_TASK or Intent.FLAG_ACTIVITY_SINGLE_TOP),
        )

    private fun firstTalk() =
        requireNotNull(
            graph.session
                ?.state
                ?.value
                ?.workspace
                ?.conversations
                ?.firstOrNull(),
        ).id

    private fun answeringFromANotice() {
        keepOpen(true)
        tap(hasText(words.apps["conversas"]!!))
        tap(hasText("Nina"))
        say("echo pronto")
        await(hasText("pronto"))
        leaveTheScreen()
        // Asked when nobody is looking.
        val talk = firstTalk()
        graph.tell { send(talk, "use bash make") }
        device.openNotification()
        val button =
            device.wait(Until.findObject(By.text(words.authorize)), SHOWN_MS)
                ?: device.wait(Until.findObject(By.text(words.authorize.uppercase())), SHOWN_MS)
        requireNotNull(button) { "no notice with a button to answer" }.click()
        until("the request was not answered") { stillAsked()?.isEmpty() == true }
        device.pressBack()
        comeBack()
        keepOpen(false)
        await(tag("ask"))
    }

    private fun inTheCar() {
        val car = FromTheCar(instrumentation, ::until)
        val talk = firstTalk()
        car.playsWhatThereIsToHear()
        car.calls(talk, "Nina")
        graph.driving = { true }
        keepOpen(true)
        leaveTheScreen()
        car.answersNotices(talk)
        comeBack()
        keepOpen(false)
        await(tag("ask"))
    }

    private fun leaving() {
        goBack()
        tap(hasText(words.apps["apps"]!!))
        tap(hasContentDescription(words.settings))
        node(tag("leave")).performScrollTo().performClick()
        node(tag("leaveNow")).performScrollTo().performClick()
        await(hasText(words.enter_title))
        // Nothing of the app keeps running by itself.
        @Suppress("DEPRECATION")
        val running = context.getSystemService(ActivityManager::class.java).getRunningServices(Int.MAX_VALUE)
        assertTrue(running.none { it.service.packageName == context.packageName && it.foreground })
    }
}
