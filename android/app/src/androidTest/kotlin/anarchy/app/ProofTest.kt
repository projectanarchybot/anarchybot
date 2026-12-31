// One touch on the notice of a proof, on an emulator, against the real server and its own browser:
// the proof is an imitated page served on the machine, and the touch on its box is this test's,
// in the place of the person's. `proofPage` says where that page is.
package anarchy.app

import anarchy.app.notify.Alive
import anarchy.shared.contract.Command
import anarchy.testing.keep
import anarchy.testing.outputs
import anarchy.testing.shell
import anarchy.testing.until
import android.app.Activity
import android.app.Notification
import android.app.NotificationManager
import android.app.PendingIntent
import android.graphics.Point
import android.os.SystemClock
import android.view.View
import android.view.ViewGroup
import android.webkit.WebView
import androidx.compose.ui.test.hasText
import androidx.test.core.app.ActivityScenario
import androidx.test.ext.junit.runners.AndroidJUnit4
import androidx.test.runner.lifecycle.ActivityLifecycleMonitorRegistry
import androidx.test.runner.lifecycle.Stage
import androidx.test.uiautomator.By
import androidx.test.uiautomator.Until
import kotlinx.serialization.json.Json
import kotlinx.serialization.json.JsonArray
import kotlinx.serialization.json.buildJsonObject
import kotlinx.serialization.json.jsonPrimitive
import kotlinx.serialization.json.put
import org.junit.Assert.assertEquals
import org.junit.Assert.assertSame
import org.junit.Assert.assertTrue
import org.junit.Test
import org.junit.runner.RunWith
import java.io.File
import java.util.UUID
import java.util.concurrent.CountDownLatch
import java.util.concurrent.TimeUnit
import kotlin.math.abs
import kotlin.math.min

/** Where the box of the imitated page is, and its side, in the pixels of the page. */
private const val BOX_X = 40
private const val BOX_Y = 300
private const val BOX_SIDE = 22

/** The least side a finger is asked to hit. */
private const val TOUCH = 44

/** What a canvas is as wide as before a picture was ever drawn on it. */
private const val UNPAINTED = 300

/** What the server is given to answer a second look. */
private const val SERVER_MS = 3_000L

/** The bot opens its browser on the server's machine, which takes a while the first time. */
private const val BOT_MS = 60_000L

/** How the picture of the page stands in the web. */
private class Picture(
    /** The person has the page in their hands. */
    val held: Boolean,
    val left: Float,
    val top: Float,
    val width: Float,
    val height: Float,
    /** The canvas has the shape of what was painted on it: else a finger lands beside what it shows. */
    val shaped: Boolean,
    /** The room the picture is in. */
    val room: Float,
    val pixels: Int,
    /** The width of the web's own page. */
    val web: Float,
    /** Pixels of the phone's screen for each of the web's page. */
    val density: Float,
) {
    /** How wide the bot's page is laid out, in its own pixels: its pictures have at most two for each. */
    private val page get() = pixels / min(density, 2f)

    /** What one pixel of the bot's page is, in those of the web. */
    val by get() = width / page

    override fun toString() = "held $held, at $left $top, $width wide in $room, $pixels pixels, web $web at $density"
}

@RunWith(AndroidJUnit4::class)
class ProofTest : Walking("proof") {
    private val page get() = argument("page")
    private lateinit var talk: String
    private val measures get() = File(outputs(), "proof-measures.md")

    @Test
    fun aTouchOnTheNoticeOfAProofOpensItAndTheBotGoesOn() {
        graph.guarded = false
        graph.choices.language("pt")
        wall.open()
        ActivityScenario.launch(MainActivity::class.java).use {
            aBotThatBrowses()
            fromAnotherPage()
            withTheAppClosed()
            overALockedPhone()
            withoutNetwork()
            signedOut()
        }
    }

    private fun aBotThatBrowses() {
        await(hasText(words.app_account_title))
        enter()
        await(hasText(words.noBot_title))
        val bot = UUID.randomUUID().toString().replace("-", "")
        elsewhere {
            tell(
                Command(
                    "addBot",
                    buildJsonObject {
                        put("agentId", bot)
                        put("ready", "research")
                        put("name", "Nina")
                        put("role", "Pesquisa")
                        put("instructions", "Pesquise.")
                        put("shape", "arch")
                        put("color", "blue")
                    },
                ),
            )
        }
        until("the bot was not made") {
            state
                ?.workspace
                ?.agents
                ?.any { it.id == bot } == true
        }
        talk = begin(listOf(bot), """tool browser_open {"url":"$page"}""")
        until("the site was not asked about", BOT_MS) { asked("web") != null }
        val yes = requireNotNull(asked("web"))
        graph.tell { answer(yes, "once", null, null) {} }
        until("the page was not opened", BOT_MS) { asked("web") == null }
        keepOpen(true)
    }

    /** In the background and on another page: touched in the shade, and back returns there. */
    private fun fromAnotherPage() {
        comeBack("#/configuracoes")
        await(hasText(words.app_leave))
        called()
        device.openNotification()
        val notice = device.wait(Until.findObject(By.textContains(pages.browser_proof)), SHOWN_MS)
        requireNotNull(notice) { "no notice of the proof" }
        measured("from another page") { notice.click() }
        val web = webView()
        enlarged()
        keep("prova", instrumentation.uiAutomation.takeScreenshot())

        // Turning the phone, the page stays in their hands and is not loaded again.
        device.setOrientationLeft()
        until("the page was let go of in turning") { picture()?.held == true }
        assertSame(web, webView())
        device.setOrientationNatural()
        enlarged()

        passes()
        keep("prova-passada", instrumentation.uiAutomation.takeScreenshot())
        device.pressBack()
        await(hasText(words.app_leave))
    }

    /** No screen of the app: the conversation is under the browser, and its way back leads there. */
    private fun withTheAppClosed() {
        instrumentation.runOnMainSync { screens().forEach(Activity::finishAndRemoveTask) }
        until("the app is still in front") { !graph.visible }
        called()
        val notice = noticed()
        measured("with the app closed") { notice.send() }
        passes()
        // The web's own way back: its words are not among the ones the apps are given.
        touch("main header button")
        await(tag("ask"))
        // The proof is over: the same touch opens the conversation, and no browser.
        leaveTheScreen()
        notice.send()
        await(tag("ask"))
        assertEquals(null, webViewNow())
    }

    private fun overALockedPhone() {
        shell("locksettings set-pin $PIN")
        leaveTheScreen()
        device.sleep()
        called()
        noticed().send()
        device.wakeUp()
        shell("wm dismiss-keyguard")
        val pin = By.pkg("com.android.systemui").clazz("android.widget.EditText")
        requireNotNull(device.wait(Until.findObject(pin), SHOWN_MS)) { "the phone did not ask who it is" }.text = PIN
        device.pressEnter()
        enlarged()
        passes()
        shell("locksettings clear --old $PIN")
    }

    /** The network falls with the page open, and then before it is opened. */
    private fun withoutNetwork() {
        leaveTheScreen()
        called()
        val notice = noticed()
        notice.send()
        enlarged()
        wall.shut()
        until("nothing says the browser was lost") { lost() }
        wall.open()
        until("the browser did not come back") { !lost() }
        enlarged()
        passes()
        device.pressBack()

        leaveTheScreen()
        called()
        val again = noticed()
        wall.shut()
        again.send()
        // Opened with nothing to load it from, the screen is there all the same.
        await(tag("botBrowser"))
        wall.open()
        enlarged()
        passes()
        device.pressBack()
    }

    /** What the notice carries, touched with nobody in: it is still opened once they are. */
    private fun signedOut() {
        leaveTheScreen()
        called()
        val server = requireNotNull(graph.session).server
        instrumentation.runOnMainSync { graph.leave() }
        comeBack("#/navegador/$talk")
        await(hasText(words.app_account_title))
        instrumentation.runOnMainSync { graph.enter(server) }
        enlarged()
        passes()
    }

    private fun asked(kind: String) =
        state
            ?.workspace
            ?.requests
            ?.find { it.conversationId == talk && it.approval.kind == kind }
            ?.approval
            ?.id

    /** The bot meets the proof with nobody looking, and calls. */
    private fun called() {
        // Kept by the service while the app is not seen, so that the call is heard of.
        instrumentation.runOnMainSync { Alive.start(context) }
        if (graph.visible) leaveTheScreen()
        graph.tell {
            send(talk, """all tool browser_open {"url":"$page"} && tool browser_hand_over {"task":"Mark the box","proof":true}""")
        }
        until("the person was not called", BOT_MS) { asked("handover") != null }
    }

    /** What the notice of the call opens when touched. */
    private fun noticed(): PendingIntent {
        val manager = context.getSystemService(NotificationManager::class.java)
        var found: PendingIntent? = null
        until("no notice of the proof") {
            found =
                manager.activeNotifications
                    // Of the call itself, not one left of an answer of the bot.
                    .find {
                        it.tag == talk &&
                            pages.browser_proof in
                            it.notification.extras
                                .getCharSequence(Notification.EXTRA_TEXT)
                                .toString()
                    }?.notification
                    ?.contentIntent
            found != null
        }
        return requireNotNull(found)
    }

    /** From the touch to the picture of the page drawn in the app. */
    private fun measured(
        how: String,
        touch: () -> Unit,
    ) {
        val began = SystemClock.uptimeMillis()
        touch()
        until("the page was never drawn $how", BOT_MS) { picture()?.let { it.pixels != UNPAINTED } == true }
        measures.appendText("- from the touch to the page drawn, $how: ${SystemClock.uptimeMillis() - began} ms\n")
    }

    /** The box, in their hands, is as large as a finger. */
    private fun enlarged() {
        try {
            until("the box was not brought to the person", BOT_MS) {
                picture()?.let { it.held && it.shaped && it.pixels != UNPAINTED && it.by * BOX_SIDE in TOUCH - 1f..3f * TOUCH } == true
            }
        } catch (error: AssertionError) {
            throw told(error)
        }
    }

    /** A failure with what the walk saw: the screen, the picture, and what the server says of the page. */
    private fun told(error: AssertionError): AssertionError {
        keep("prova-falhou", instrumentation.uiAutomation.takeScreenshot())
        // A second look at the same browser, which the server answers with how it stands.
        web(
            """(() => { const s = new WebSocket(location.origin.replace('http', 'ws') + '/browser/$talk');
            s.onmessage = (m) => { if (typeof m.data === 'string') { window.stood = m.data; s.close() } } })()""",
        )
        SystemClock.sleep(SERVER_MS)
        val seen =
            web(
                """(() => { const c = document.querySelector('canvas'); if (!c) return window.stood;
                const r = c.parentElement.getBoundingClientRect();
                const colour = (x, y) => Array.from(c.getContext('2d').getImageData(x, y, 1, 1).data).join(',');
                return [c.getAttribute('style'), 'room ' + [r.x, r.y, r.width, r.height], 'painted ' + c.width + 'x' + c.height,
                  'middle ' + colour(c.width / 2, c.height / 2), 'corner ' + colour(1, 1), 'heard ' + window.heard, window.stood].join(' | ') })()""",
            )
        return AssertionError("${error.message}: ${picture()} | $seen", error)
    }

    /** The person marks the box; the browser goes back to the bot by itself. */
    private fun passes() {
        enlarged()
        // Still, so that the finger lands where the box is.
        var before = emptyList<Float>()
        until("the picture did not stand still") {
            val now = requireNotNull(picture())
            val place = listOf(now.left, now.top, now.width, now.height)
            // Turned, the phone's view and the web's page take the new size one after the other.
            val still = place == before && abs(webView().width - now.web * now.density) < now.density
            before = place
            if (!still) SystemClock.sleep(500)
            still
        }
        // Told with a failure: what the web heard of the finger.
        web("""addEventListener('mousedown', (e) => { window.heard = [e.target.tagName, e.offsetX, e.offsetY] }, true)""")
        val at = requireNotNull(picture())
        val middle = BOX_SIDE / 2f
        tapWeb(at.left + (BOX_X + middle) * at.by, at.top + (BOX_Y + middle) * at.by, at.web)
        try {
            until("the browser did not go back to the bot", BOT_MS) { picture()?.held == false }
        } catch (error: AssertionError) {
            throw told(error)
        }
        until("the call stayed", BOT_MS) { asked("handover") == null }
    }

    private fun screens() =
        Stage.entries
            .filter { it != Stage.DESTROYED }
            .flatMap { ActivityLifecycleMonitorRegistry.getInstance().getActivitiesInStage(it) }

    private fun views(view: View): List<View> =
        listOf(view) + ((view as? ViewGroup)?.let { group -> (0 until group.childCount).flatMap { views(group.getChildAt(it)) } }.orEmpty())

    private fun webViewNow(): WebView? {
        var found: WebView? = null
        instrumentation.runOnMainSync {
            found =
                ActivityLifecycleMonitorRegistry
                    .getInstance()
                    .getActivitiesInStage(Stage.RESUMED)
                    .flatMap { views(it.window.decorView) }
                    .filterIsInstance<WebView>()
                    .firstOrNull()
        }
        return found
    }

    private fun webView(): WebView {
        waitOnScreen("no browser on screen") { webViewNow() != null }
        return requireNotNull(webViewNow())
    }

    /** The web says in an alert that it lost the browser. */
    private fun lost() = web("!!document.querySelector('[role=alert]')") == "true"

    /** What a script gives in the page shown, as JSON; `null` where there is no page. */
    private fun web(script: String): String {
        // Asked through the screen too, which is only drawn while the test looks at it.
        compose.waitForIdle()
        val view = webViewNow() ?: return "null"
        var said = "null"
        val heard = CountDownLatch(1)
        instrumentation.runOnMainSync {
            view.evaluateJavascript(script) {
                said = it
                heard.countDown()
            }
        }
        heard.await(SHOWN_MS, TimeUnit.MILLISECONDS)
        return said
    }

    private fun numbers(script: String): JsonArray? = Json.parseToJsonElement(web(script)) as? JsonArray

    private fun picture(): Picture? {
        val said =
            numbers(
                """(() => { const c = document.querySelector('canvas'); if (!c) return null; const r = c.getBoundingClientRect();
                return [c.getAttribute('role') === 'application' ? 1 : 0, r.x, r.y, r.width, r.height, Math.abs(r.height / r.width - c.height / c.width) < 0.01 ? 1 : 0, c.parentElement.clientWidth, c.width, innerWidth, devicePixelRatio] })()""",
            ) ?: return null
        val of = said.map { it.jsonPrimitive.content.toFloat() }
        return Picture(of[0] == 1f, of[1], of[2], of[3], of[4], of[5] == 1f, of[6], of[7].toInt(), of[8], of[9])
    }

    /** A finger on the screen, where this point of the web's page is. */
    private fun tapWeb(
        x: Float,
        y: Float,
        web: Float,
    ) {
        val view = webView()
        val corner = IntArray(2)
        instrumentation.runOnMainSync { view.getLocationOnScreen(corner) }
        val pixels = view.width / web
        val there = Point(corner[0] + (x * pixels).toInt(), corner[1] + (y * pixels).toInt())
        assertTrue("$there is outside the screen", device.click(there.x, there.y))
    }

    /** As a finger does, on what the web shows under this selector. */
    private fun touch(selector: String) {
        val said =
            numbers(
                """(() => { const r = document.querySelector('$selector').getBoundingClientRect();
                return [r.x + r.width / 2, r.y + r.height / 2, innerWidth] })()""",
            )
        val of = requireNotNull(said) { "nothing of $selector" }.map { it.jsonPrimitive.content.toFloat() }
        tapWeb(of[0], of[1], of[2])
    }
}
