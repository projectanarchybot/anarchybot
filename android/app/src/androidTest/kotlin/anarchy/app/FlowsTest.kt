// The flows of the app on an emulator, against the real server with the imitated engine. One server
// and one installation, so it is one walk in order. `port` and `code` say where the server is;
// `adb reverse` brings it to the port `behind` of the device.
package anarchy.app

import anarchy.app.notify.Alive
import anarchy.shared.contract.Command
import android.Manifest
import android.app.ActivityManager
import android.content.ContentValues
import android.content.Intent
import android.content.pm.ShortcutManager
import android.graphics.Bitmap
import android.net.Uri
import android.os.ParcelFileDescriptor
import android.os.SystemClock
import android.provider.MediaStore
import androidx.compose.ui.geometry.Rect
import androidx.compose.ui.graphics.asAndroidBitmap
import androidx.compose.ui.semantics.SemanticsActions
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
import androidx.compose.ui.test.performTextReplacement
import androidx.compose.ui.test.printToLog
import androidx.core.content.FileProvider
import androidx.test.core.app.ActivityScenario
import androidx.test.ext.junit.runners.AndroidJUnit4
import androidx.test.platform.app.InstrumentationRegistry
import androidx.test.rule.GrantPermissionRule
import androidx.test.uiautomator.By
import androidx.test.uiautomator.UiDevice
import androidx.test.uiautomator.Until
import kotlinx.serialization.json.JsonObject
import org.junit.After
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Rule
import org.junit.Test
import org.junit.runner.RunWith
import java.io.File

private const val PATIENCE_MS = 30_000L
private const val SHOWN_MS = 10_000L
private const val LOOK_MS = 100L
private const val PIN = "1234"

/** What the imitated voice hears in any recording, without the full stop of the sentence. */
private const val HEARD = "Lembra de pagar a conta de luz sexta"

@RunWith(AndroidJUnit4::class)
class FlowsTest {
    @get:Rule
    val compose = createEmptyComposeRule()

    @get:Rule
    val notices: GrantPermissionRule =
        GrantPermissionRule.grant(Manifest.permission.POST_NOTIFICATIONS)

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
        shell("locksettings clear --old $PIN")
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

    /**
     * Pressed as a screen reader does, for a button just typed or scrolled to: the keyboard may still
     * be coming or changing, and a finger aimed at the button lands on what moves into its place.
     */
    private fun press(matcher: SemanticsMatcher) {
        node(matcher and isEnabled()).performSemanticsAction(SemanticsActions.OnClick)
    }

    /** By the arrow on the screen: the back of the system first closes the keyboard, when there is one. */
    private fun goBack() = tap(hasContentDescription(words.back))

    private fun tag(name: String) = hasTestTag(name)

    private fun say(text: String) {
        node(tag("ask")).performTextInput(text)
        press(tag("send"))
    }

    /** Light and dark, beside which the pictures of the web at the same width are looked at. */
    private fun picture(name: String) {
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
            arrangingTheBoard()
            markingTheAgenda()
            talkingAloud()
            sharingFromAnotherApp()
            comingByAShortcut()
            inTheCar()
            picturesOfWidgets(context, outputs())
            pressingAWidget(context, wall)
            lockingTheScreen()
            leaving()
        }
    }

    private fun comingIn() {
        await(hasText(words.enter_title))
        picture("entrar")
        everythingIsNamed()
        node(tag("address")).performTextInput("http://127.0.0.1:$port")
        node(tag("code")).performTextInput(requireNotNull(arguments.getString("code")) { "give the code" })
        press(hasText(words.enter_button))
        await(hasText(words.noBot_title))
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
        reach(tag("createBot"))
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
    private fun comeBack() = arrive {}

    private fun voice() =
        graph.session
            ?.state
            ?.value
            ?.workspace
            ?.voice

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
        val car = FromTheCar(instrumentation)
        val talk = firstTalk()
        // The car tells of a voice that is off, and the walk has turned it on.
        graph.tell {
            open(talk)
            ask(Command("voiceRemove", JsonObject(emptyMap()))) {}
        }
        until("the voice was not turned off") { voice() == "off" }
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

    /** A button of a form or a sheet that may be below what shows of it. */
    private fun reach(matcher: SemanticsMatcher) {
        node(matcher).performScrollTo()
        press(matcher)
    }

    /** As the launcher, a notice or another app do, over the screen that is there. */
    private fun arrive(how: Intent.() -> Unit) {
        context.startActivity(
            Intent(context, MainActivity::class.java)
                .addFlags(Intent.FLAG_ACTIVITY_NEW_TASK or Intent.FLAG_ACTIVITY_SINGLE_TOP)
                .apply(how),
        )
    }

    private fun arriveAt(place: String) = arrive { putExtra(EXTRA_PLACE, place) }

    private fun largeAndBack(name: String) {
        shell("settings put system font_scale 2.0")
        compose.waitForIdle()
        picture("$name-letras-grandes")
        shell("settings put system font_scale 1.0")
        compose.waitForIdle()
    }

    private fun arrangingTheBoard() {
        goBack()
        tap(hasText(words.apps["quadro"]!!))
        tap(tag("addTask"))
        node(tag("taskName")).performTextInput("Comprar o presente")
        device.setOrientationLeft()
        await(hasText("Comprar o presente"))
        device.setOrientationNatural()
        reach(tag("saveTask"))
        await(hasText("Comprar o presente"))
        picture("quadro")
        everythingIsNamed()
        largeAndBack("quadro")

        // Made without network: on screen at once, and kept by the server when it is back.
        wall.shut()
        await(tag("offline"))
        tap(tag("addTask"))
        node(tag("taskName")).performTextInput("Regar as plantas")
        reach(tag("saveTask"))
        await(hasText("Regar as plantas"))
        wall.open()
        awaitGone(tag("offline"))
        await(hasText("Regar as plantas"))
        assertTrue(compose.onAllNodes(hasText("Regar as plantas")).fetchSemanticsNodes().size == 1)
    }

    private fun markingTheAgenda() {
        tap(hasText(words.apps["apps"]!!))
        tap(hasText(words.apps["agenda"]!!))
        // With no calendar linked the agenda offers to link one, as the web.
        await(tag("calendarAddress"))
        picture("agenda-ligar")
        everythingIsNamed()
        tap(hasText(words.linking_other))
        val calendar = requireNotNull(arguments.getString("calendar")) { "give the calendar" }
        node(tag("calendarAddress")).performTextInput(calendar)
        node(hasContentDescription(words.linking_user)).performTextInput("ana")
        node(hasContentDescription(words.linking_password)).performTextInput("senha-do-app")
        press(hasText(words.linking_link))
        await(hasText("Reunião", substring = true))
        tap(tag("addEvent"))
        node(tag("eventName")).performTextInput("Dentista")
        reach(tag("saveEvent"))
        await(hasText("Dentista", substring = true))
        // Until the answer holds it, what was just written is only shown, and cannot be changed.
        compose.waitUntil(PATIENCE_MS) {
            graph.session
                ?.state
                ?.value
                ?.writes
                ?.isEmpty() == true
        }
        tap(hasText("Dentista", substring = true))
        tap(hasText(words.agendaPage_change))
        node(tag("eventName")).performTextReplacement("Dentista da Nina")
        reach(tag("saveEvent"))
        await(hasText("Dentista da Nina", substring = true))
        picture("agenda")
        everythingIsNamed()
        largeAndBack("agenda")
        device.pressBack()
        await(hasText(words.appsPage_work))
    }

    /** The voice of the server begins turned off, so the microphone first offers to get it. */
    private fun talkingAloud() {
        tap(hasText(words.apps["inicio"]!!))
        tap(tag("talk"))
        await(hasText(words.voice_title))
        picture("voz")
        everythingIsNamed()
        reach(hasText(words.voice_get))
        await(hasText(words.voice_on))
        device.pressBack()
        awaitGone(hasText(words.voice_title))
        until("the voice was not turned on") { voice() == "on" }

        // The microphone is asked for on the first use only: after this it listens at once.
        tap(tag("talk"))
        val allow = By.res("com.android.permissioncontroller", "permission_allow_foreground_only_button")
        requireNotNull(device.wait(Until.findObject(allow), SHOWN_MS)) { "the system did not ask for the microphone" }.click()
        tap(tag("talk"))
        recording()
        picture("voz-ditando")
        everythingIsNamed()
        tap(tag("recorded"))
        await(hasText(HEARD, substring = true))

        // The same, kept as a recording: it goes as it is, and the answer can be heard.
        tap(tag("talk"))
        recording()
        tap(hasText(words.voice_asAudio))
        await(tag("listen"))
        picture("conversa-falada")
        everythingIsNamed()
        tap(tag("listen"))
        compose.waitUntil(PATIENCE_MS) { graph.player.elapsed > 0 }
        assertNull(graph.player.failed)
        goBack()
    }

    /** Until some of it was recorded: finishing right away would send nothing. */
    private fun recording() =
        await(
            hasContentDescription(words.voice_recording, substring = true) and
                !hasContentDescription("${words.voice_recording} 0:00"),
        )

    private fun sharingFromAnotherApp() {
        arrive {
            action = Intent.ACTION_SEND
            type = "text/plain"
            putExtra(Intent.EXTRA_TEXT, "um endereço para ver")
        }
        await(hasText(words.share_title))
        picture("compartilhar")
        everythingIsNamed()
        device.setOrientationLeft()
        await(hasText("um endereço para ver"))
        device.setOrientationNatural()
        // Closed by the back of the system: nothing was sent.
        device.pressBack()
        awaitGone(hasText(words.share_title))

        // What is of the app itself is never taken, whoever asks.
        val own = File(context.cacheDir, "taken").apply { mkdirs() }.resolve("segredo.txt")
        own.writeText("segredo")
        shareFile(FileProvider.getUriForFile(context, "${context.packageName}.files", own))
        await(hasText(words.share_empty))
        device.pressBack()
        awaitGone(hasText(words.share_title))

        val given =
            ContentValues().apply {
                put(MediaStore.Downloads.DISPLAY_NAME, "recibo.txt")
                put(MediaStore.Downloads.MIME_TYPE, "text/plain")
            }
        val uri = requireNotNull(context.contentResolver.insert(MediaStore.Downloads.EXTERNAL_CONTENT_URI, given))
        requireNotNull(context.contentResolver.openOutputStream(uri)).use { it.write("um recibo".toByteArray()) }
        shareFile(uri)
        await(hasText("recibo.txt"))
        largeAndBack("compartilhar")
        reach(hasText(words.share_put))
        reach(tag("shareSend"))
        awaitGone(hasText(words.share_title))
        await(hasText(words.share_putRequest, substring = true))
        context.contentResolver.delete(uri, null, null)
    }

    private fun shareFile(uri: Uri) =
        arrive {
            action = Intent.ACTION_SEND
            type = "text/plain"
            putExtra(Intent.EXTRA_STREAM, uri)
            addFlags(Intent.FLAG_GRANT_READ_URI_PERMISSION)
        }

    private fun comingByAShortcut() {
        val shortcuts = context.getSystemService(ShortcutManager::class.java).manifestShortcuts
        assertTrue("shortcuts of the icon: $shortcuts", shortcuts.size == 3)
        arriveAt("#/pedidos")
        await(hasText(words.app_channelRequests))
        arriveAt("#/nova")
        await(tag("newText"))
        // With the voice on, it listens at once.
        arriveAt("#/falar")
        await(tag("recorder"))
        device.pressBack()
        awaitGone(tag("recorder"))
    }

    private fun lockingTheScreen() {
        tap(hasText(words.apps["apps"]!!))
        tap(hasContentDescription(words.settings))
        // With no lock on the device there is nothing to open the app with.
        reach(hasText(words.app_lock))
        await(hasText(words.app_lockMissing))
        shell("locksettings set-pin $PIN")
        reach(hasText(words.app_lock))
        awaitGone(hasText(words.app_lockMissing))
        instrumentation.runOnMainSync { graph.grace = 0 }

        device.pressHome()
        until("the app is still in front") { !graph.visible }
        comeBack()
        // The test draws the app only while it looks at it, and the closed screen is what asks.
        await(tag("unlock"))
        compose.waitForIdle()
        val pin = By.pkg("com.android.systemui").clazz("android.widget.EditText")
        // Asked at once. Leaving the prompt leaves the app closed.
        assertTrue("the system did not ask who it is", device.wait(Until.hasObject(pin), SHOWN_MS))
        // The first back may only put the keyboard away.
        device.pressBack()
        if (!device.wait(Until.gone(pin), SHOWN_MS)) device.pressBack()
        assertTrue(graph.locked)
        picture("trancado")
        everythingIsNamed()
        tap(tag("unlock"))
        val field = requireNotNull(device.wait(Until.findObject(pin), SHOWN_MS)) { "the system did not ask again" }
        field.text = PIN
        device.pressEnter()
        until("still locked") { !graph.locked }
        // What was open is where it was left.
        await(hasText(words.app_leave))
        reach(hasText(words.app_lock))
        shell("locksettings clear --old $PIN")
    }

    /** From the settings, where the lock was just turned off. */
    private fun leaving() {
        node(tag("leave")).performScrollTo().performClick()
        node(tag("leaveNow")).performScrollTo().performClick()
        await(hasText(words.enter_title))
        // Nothing of the server stays for the widgets.
        assertTrue(
            graph.shelf.pending.isEmpty() &&
                graph.shelf.fetched.items
                    .isEmpty(),
        )
        // Nothing of the app keeps running by itself.
        @Suppress("DEPRECATION")
        val running = context.getSystemService(ActivityManager::class.java).getRunningServices(Int.MAX_VALUE)
        assertTrue(running.none { it.service.packageName == context.packageName && it.foreground })
    }
}
