// The store on an emulator, against a server whose services are all a pretended one: linking by way of
// the browser, giving up, coming back after the app was closed, a service offered in a conversation, who
// only looks, large letters and the names TalkBack says.
package anarchy.app

import anarchy.app.screens.Linking
import anarchy.app.screens.Opened
import anarchy.testing.outputs
import anarchy.testing.until
import android.app.Activity
import android.app.Instrumentation
import android.content.Intent
import android.net.Uri
import android.os.SystemClock
import androidx.compose.ui.test.SemanticsMatcher
import androidx.compose.ui.test.click
import androidx.compose.ui.test.hasContentDescription
import androidx.compose.ui.test.hasSetTextAction
import androidx.compose.ui.test.hasText
import androidx.compose.ui.test.performScrollToNode
import androidx.compose.ui.test.performTextInput
import androidx.compose.ui.test.performTouchInput
import androidx.core.net.toUri
import androidx.test.core.app.ActivityScenario
import androidx.test.ext.junit.runners.AndroidJUnit4
import okhttp3.OkHttpClient
import okhttp3.Request
import org.junit.Assert.assertEquals
import org.junit.Assert.assertNull
import org.junit.Test
import org.junit.runner.RunWith
import java.io.File

private const val SERVICE = "notion"

@RunWith(AndroidJUnit4::class)
class ShopScreenTest : Walking("shop") {
    /** What the app asked a browser to open. No browser of the emulator is started. */
    private val asked = mutableListOf<Uri>()
    private val browser =
        object : Instrumentation.ActivityMonitor() {
            override fun onStartActivity(intent: Intent): Instrumentation.ActivityResult? {
                val address = intent.data?.takeIf { intent.action == Intent.ACTION_VIEW && it.scheme == "http" }
                address ?: return null
                asked += address
                return Instrumentation.ActivityResult(Activity.RESULT_OK, null)
            }
        }

    /** As a browser with no session of the server, which is what the tab over the app is. */
    private val tab = OkHttpClient.Builder().followRedirects(false).build()

    /** The service says yes and the server hands the app its way back, which is followed. */
    private fun signIn(page: Uri) {
        val back =
            tab.newCall(Request.Builder().url(page.toString()).build()).execute().use {
                requireNotNull(it.header("Location")) { "the service sent nobody back: ${it.code}" }
            }
        val handed = tab.newCall(Request.Builder().url(back).build()).execute().use { it.body.string() }
        val link = requireNotNull(Regex("anarchybot://signin/return\\?[^\"]*").find(handed)) { "no way back to the app" }
        context.startActivity(
            Intent(Intent.ACTION_VIEW, link.value.replace("&amp;", "&").toUri())
                .setPackage(context.packageName)
                .addFlags(Intent.FLAG_ACTIVITY_NEW_TASK),
        )
    }

    private val service: SemanticsMatcher get() = tag("service:$SERVICE")

    private fun openStore() {
        tap(hasText(words.apps["apps"]!!))
        node(tag("searchApps")).performTextInput(words.apps["prontos"]!!)
        tap(hasText(words.apps["prontos"]!!) and !hasSetTextAction())
    }

    private fun openService() {
        node(tag("shop")).performScrollToNode(service)
        tap(service)
    }

    @Test
    fun aWalkThroughTheStore() {
        graph.guarded = false
        graph.choices.language("pt")
        wall.open()
        instrumentation.addMonitor(browser)
        try {
            ActivityScenario.launch(MainActivity::class.java).use {
                lookingAround()
                givingUp()
                startingAgain()
            }
            // The app was closed while the person was in the browser.
            ActivityScenario.launch(MainActivity::class.java).use {
                comingBack()
                beingOffered()
                onlyLooking()
            }
        } finally {
            instrumentation.removeMonitor(browser)
        }
    }

    private fun lookingAround() {
        comeInWithABot()
        val from = SystemClock.uptimeMillis()
        openStore()
        await(tag("chip:services"))
        await(hasText(pages.shop_nothingLinked))
        File(outputs(), "shop-measures.md").writeText("Store open, first time: ${SystemClock.uptimeMillis() - from} ms\n")
        picture("loja")
        everythingIsNamed()
        largeAndBack("loja")
        tap(tag("chip:services"))
        node(tag("shop")).performScrollToNode(service)
        picture("loja-servicos")
        everythingIsNamed()
        tap(service)
        await(tag("serviceGo"))
        picture("loja-servico")
        everythingIsNamed()
        largeAndBack("loja-servico")
    }

    private fun givingUp() {
        // Two touches, one sign-in. Both at once: after the first the button leaves with the answer.
        node(tag("serviceGo")).performTouchInput {
            click()
            click()
        }
        waitOnScreen("no page to sign in at") { asked.isNotEmpty() }
        assertEquals(1, asked.size)
        leaveTheScreen()
        comeBack()
        await(hasText(pages.shop_closed))
        picture("loja-desistiu")
        tap(hasText(words.cancel))
    }

    private fun startingAgain() {
        openService()
        await(hasText(pages.shop_unfinished))
        tap(tag("serviceGo"))
        waitOnScreen("no page to sign in at again") { asked.size == 2 }
        instrumentation.waitForIdleSync()
        // What is kept for when the system closes the app: which page, and it is enough to come back to it.
        assertEquals(SERVICE, Linking(graph.choices).opened?.key)
    }

    private fun comingBack() {
        await(tag("serviceStatus"))
        signIn(asked.last())
        await(hasText(pages.shop_linkedMine))
        until("the sign-in was not forgotten") { graph.choices.signing() == null }
        assertNull(graph.choices.signing())
        picture("loja-servico-ligado")
        everythingIsNamed()
        tap(tag("serviceUnlink"))
        awaitGone(tag("serviceStatus"))
    }

    private fun beingOffered() {
        val bot = requireNotNull(state?.bots?.firstOrNull()).id
        comeBack("#/nova/$bot")
        say("tool offer_service {\"words\":\"Notion\"}")
        await(tag("serviceOffer"))
        await(hasContentDescription(pages.shop_offered("Notion")))
        picture("loja-oferta")
        everythingIsNamed()
        tap(hasContentDescription(pages.shop_offered("Notion")))
        await(tag("serviceGo"))
        tap(hasText(words.cancel))
    }

    private fun onlyLooking() {
        val viewer = invited("Bia", "viewer")
        comeBack("#/")
        // A page left open is of who opened it, not of who comes in next.
        instrumentation.runOnMainSync { graph.linking.open(Opened(SERVICE)) }
        enterAs(viewer)
        assertNull(graph.linking.opened)
        openStore()
        await(tag("chip:services"))
        awaitGone(tag("put:home"))
        tap(tag("chip:services"))
        openService()
        await(tag("serviceStatus"))
        awaitGone(tag("serviceGo"))
        picture("loja-so-olha")
    }
}
