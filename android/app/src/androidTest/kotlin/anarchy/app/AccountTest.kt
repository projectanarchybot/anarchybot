// Coming in through the account on an emulator. The site of the accounts and the door of the home
// are imitated in front of a real server, which is what is come into: the cookie given at the door
// is one that the server itself gave for its code.
package anarchy.app

import anarchy.shared.link.Address
import anarchy.shared.link.Door
import anarchy.shared.link.Entry
import anarchy.shared.link.Server
import anarchy.shared.link.addressOf
import anarchy.testing.Wall
import anarchy.testing.until
import androidx.compose.ui.test.hasContentDescription
import androidx.compose.ui.test.hasText
import androidx.compose.ui.test.performTextInput
import androidx.compose.ui.test.performTextReplacement
import androidx.test.core.app.ActivityScenario
import androidx.test.ext.junit.runners.AndroidJUnit4
import org.junit.After
import org.junit.Assert.assertEquals
import org.junit.Assert.assertNull
import org.junit.Test
import org.junit.runner.RunWith

private const val EMAIL = "marina@exemplo.com"
private const val PASSWORD = "uma senha de teste"

@RunWith(AndroidJUnit4::class)
class AccountTest : Walking("account") {
    /** What the site and the door say now, which each step of the walk changes. */
    @Volatile private var computers = 2

    @Volatile private var mailed = false

    @Volatile private var refusing = false

    @Volatile private var signedOut = false

    @Volatile private var given = ""

    private val service by lazy { Wall(port, argument("behind").toInt(), ::answer) }

    private fun answer(
        head: String,
        body: String,
    ): String? {
        val line = head.substringBefore("\r\n")
        return when {
            "/api/app/sign-in " in line ->
                if (PASSWORD in body) json(200, """{"token":"t"}""") else json(403, """{"error":"wrong"}""")
            "/api/app/sign-out " in line -> {
                signedOut = true
                json(200, "{}")
            }
            "/api/app/computers " in line ->
                if ("Authorization:" in head) json(200, listed()) else json(401, """{"error":"ended"}""")
            "/api/app/ticket " in line -> json(200, """{"ticket":"first"}""")
            "/api/app/sure " in line -> json(200, if (mailed) """{"ticket":"sure"}""" else """{"waits":true}""")
            line.startsWith("POST /enter ") -> if ("sure" in body) inside() else atTheDoor("waiting")
            line.startsWith("GET /session ") && "-arrival-" in head -> atTheDoor(if (refusing) "refused" else "waiting")
            else -> null
        }
    }

    private fun listed(): String {
        val home = """{"id":1,"label":"Casa","address":"$address","online":true}"""
        val office = """{"id":2,"label":"Loja","address":"$address","online":false,"seenAt":0}"""
        return """{"computers":[${if (computers > 1) "$home,$office" else home}]}"""
    }

    private fun json(
        status: Int,
        body: String,
        more: String = "",
    ) = "HTTP/1.1 $status x\r\nContent-Type: application/json\r\n${more}Content-Length: ${body.encodeToByteArray().size}\r\n" +
        "Connection: close\r\n\r\n$body"

    private fun atTheDoor(arrival: String) =
        json(
            401,
            """{"arrival":"$arrival","computer":"Casa","sure":"$address/sure"}""",
            "Set-Cookie: anarchy-arrival-casa=1\r\n",
        )

    private fun inside() = "HTTP/1.1 204 x\r\nSet-Cookie: $given\r\nConnection: close\r\nContent-Length: 0\r\n\r\n"

    /** A cookie of the real server, as who types its code gets one. */
    private fun cameByCode(): Server {
        val entry = Door("Android test").enter(addressOf(address) as Address.Good, argument("code"))
        return (entry as Entry.In).server
    }

    @After
    fun noService() {
        instrumentation.runOnMainSync {
            graph.leave()
            graph.site = null
        }
        service.shut()
    }

    @Test
    fun whoEnteredStaysInAndWhoLeftComesInByTheAccount() {
        graph.guarded = false
        graph.choices.language("pt")
        service.open()
        // In before the app knew of accounts, as an update finds it.
        val before = cameByCode()
        given = cameByCode().cookie
        instrumentation.runOnMainSync {
            graph.enter(before)
            graph.site = address
        }
        ActivityScenario.launch(MainActivity::class.java).use {
            await(hasText(words.noBot_title))
            assertNull(graph.session!!.server.computer)
            instrumentation.runOnMainSync { graph.leave() }
            signingIn()
            choosingAndWaitingForTheEmail()
            leavingTheAccount()
            beingRefused()
        }
    }

    private fun signingIn() {
        await(hasText(words.app_account_title))
        picture("conta-entrar")
        everythingIsNamed()
        node(tag("email")).performTextInput(EMAIL)
        node(tag("password")).performTextInput("outra")
        press(tag("enter"))
        await(hasText(words.app_account_wrong))
        picture("conta-senha-errada")
        node(tag("password")).performTextReplacement(PASSWORD)
        press(tag("enter"))
    }

    private fun choosingAndWaitingForTheEmail() {
        await(hasText(words.app_account_servers))
        picture("conta-servidores")
        everythingIsNamed()
        tap(hasText("Casa"))
        await(hasText(words.app_account_mailTitle))
        picture("conta-veja-o-email")
        everythingIsNamed()
        mailed = true
        await(hasText(words.noBot_title))
        val server = graph.session!!.server
        assertEquals(1L, server.computer)
        assertEquals("Casa", server.label)
        assertEquals(address, server.origin)
        tap(hasText(words.createBot))
        makeBot()
        reach(tag("createBot"))
        await(tag("ask"))
    }

    private fun leavingTheAccount() {
        tap(hasText(words.apps["apps"]!!))
        tap(hasContentDescription(words.settings))
        await(hasText(EMAIL, substring = true))
        picture("conta-configuracoes")
        instrumentation.runOnMainSync { graph.leave() }
        until("the account was not told the device left") { signedOut }
    }

    /** With one computer it opens by itself, and a "no" on another device ends the wait. */
    private fun beingRefused() {
        computers = 1
        mailed = false
        await(hasText(words.app_account_title))
        node(tag("email")).performTextReplacement(EMAIL)
        node(tag("password")).performTextReplacement(PASSWORD)
        press(tag("enter"))
        await(hasText(words.app_account_mailTitle))
        refusing = true
        await(hasText(pages.door_refused_ask))
        picture("conta-recusado")
    }
}
