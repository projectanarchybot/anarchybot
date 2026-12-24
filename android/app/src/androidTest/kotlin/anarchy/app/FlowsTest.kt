// The flows of the app on an emulator, against the real server with the imitated engine. One server
// and one installation, so it is one walk in order. `port` and `code` say where the server is;
// `adb reverse` brings it to the port `behind` of the device.
package anarchy.app

import android.Manifest
import android.app.ActivityManager
import androidx.compose.ui.test.assertIsDisplayed
import androidx.compose.ui.test.hasContentDescription
import androidx.compose.ui.test.hasText
import androidx.compose.ui.test.performClick
import androidx.compose.ui.test.performScrollTo
import androidx.compose.ui.test.performTextInput
import androidx.test.core.app.ActivityScenario
import androidx.test.ext.junit.runners.AndroidJUnit4
import androidx.test.rule.GrantPermissionRule
import androidx.test.uiautomator.By
import androidx.test.uiautomator.Until
import org.junit.Assert.assertTrue
import org.junit.Rule
import org.junit.Test
import org.junit.runner.RunWith

@RunWith(AndroidJUnit4::class)
class FlowsTest : Walking() {
    @get:Rule
    val notices: GrantPermissionRule =
        GrantPermissionRule.grant(Manifest.permission.POST_NOTIFICATIONS, Manifest.permission.RECORD_AUDIO)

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
        typeTheWayIn()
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
