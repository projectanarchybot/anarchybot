// Coming in through the account, against a site and a home imitated here.
package anarchy.shared

import anarchy.shared.cache.Signed
import anarchy.shared.link.Account
import anarchy.shared.link.Door
import anarchy.shared.link.Said
import anarchy.shared.link.Server
import anarchy.shared.link.Why
import anarchy.shared.link.askedOf
import anarchy.shared.state.Pauses
import anarchy.shared.state.Problem
import anarchy.shared.state.SigningIn
import anarchy.shared.state.Step
import anarchy.shared.state.Vault
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.cancel
import kotlinx.coroutines.flow.first
import kotlinx.coroutines.runBlocking
import kotlinx.coroutines.withTimeout
import okhttp3.MediaType.Companion.toMediaType
import okhttp3.OkHttpClient
import okhttp3.Protocol
import okhttp3.Request
import okhttp3.Response
import okhttp3.ResponseBody.Companion.toResponseBody
import okio.Buffer
import org.junit.After
import org.junit.Assert.assertEquals
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test
import java.io.IOException
import java.net.InetAddress
import java.net.ServerSocket
import java.util.concurrent.CopyOnWriteArrayList
import kotlin.concurrent.thread

private const val PATIENCE_MS = 10_000L

/** A site that answers without a network. It gives a status and what is said, or nothing as who is not there. */
private class Site(
    private val answer: (Request, String) -> Pair<Int, String>?,
) {
    /** Every request, as its address and its body. */
    val asked = CopyOnWriteArrayList<Pair<String, String>>()

    val client =
        OkHttpClient
            .Builder()
            .addInterceptor { chain ->
                val request = chain.request()
                val body = Buffer().also { request.body?.writeTo(it) }.readUtf8()
                asked += request.url.toString() to body
                val (status, said) = answer(request, body) ?: throw IOException("nobody there")
                Response
                    .Builder()
                    .request(request)
                    .protocol(Protocol.HTTP_1_1)
                    .code(status)
                    .message("x")
                    .body(said.toResponseBody("application/json".toMediaType()))
                    .build()
            }.build()
}

/** The door of a home: lets in who brings the ticket that says the person said it is them. */
private class Home {
    private val door = ServerSocket(0, 50, InetAddress.getByName("127.0.0.1"))
    val origin = "http://127.0.0.1:${door.localPort}"

    @Volatile var arrival = "waiting"

    init {
        thread {
            while (!door.isClosed) {
                val from = runCatching { door.accept() }.getOrNull() ?: break
                from.use {
                    val said = it.getInputStream().bufferedReader()
                    var length = 0
                    val first = said.readLine().orEmpty()
                    while (true) {
                        val line = said.readLine()
                        if (line.isNullOrEmpty()) break
                        if (line.startsWith("Content-Length:", true)) length = line.substringAfter(':').trim().toInt()
                    }
                    val body = CharArray(length).also { piece -> said.read(piece) }.concatToString()
                    it.getOutputStream().write(answer(first, body).encodeToByteArray())
                }
            }
        }
    }

    private fun answer(
        first: String,
        body: String,
    ): String {
        if (first.startsWith("POST /enter") && "sure" in body) {
            return "HTTP/1.1 204 x\r\nSet-Cookie: __Host-anarchy-casa=ok; Secure\r\nConnection: close\r\n\r\n"
        }
        val said = """{"arrival":"$arrival","computer":"Casa","sure":"there"}"""
        return "HTTP/1.1 401 x\r\nSet-Cookie: __Host-anarchy-arrival-casa=1\r\nContent-Type: application/json\r\n" +
            "Content-Length: ${said.length}\r\nConnection: close\r\n\r\n$said"
    }

    fun close() = door.close()
}

private class Safe : Vault {
    var kept: Signed? = null

    override fun signed() = kept

    override fun sign(signed: Signed?) {
        kept = signed
    }
}

class SigningInTest {
    private val home = Home()
    private val safe = Safe()
    private val scope = CoroutineScope(Dispatchers.Default)
    private val entered = CopyOnWriteArrayList<Server>()

    @Volatile private var computers = 1

    @Volatile private var mailed = false

    private val site =
        Site { request, body ->
            when (request.url.encodedPath) {
                "/api/app/sign-in" -> if ("certa" in body) 200 to """{"token":"t"}""" else 403 to """{"error":"wrong"}"""
                "/api/app/computers" -> 200 to listed()
                "/api/app/ticket" -> 200 to """{"ticket":"first"}"""
                "/api/app/sure" -> 200 to if (mailed) """{"ticket":"sure"}""" else """{"waits":true}"""
                else -> 200 to "{}"
            }
        }

    private val signing =
        SigningIn(
            Account("http://site.test", null, "Android test", client = site.client),
            safe,
            { Door("Android test") },
            scope,
            { entered += it },
            Pauses(door = 20, mail = 40, list = 20),
        )

    private fun listed(): String {
        val one = """{"id":1,"label":"Casa","address":"${home.origin}","online":true,"house":"192.168.0.2:443"}"""
        val two = """{"id":2,"label":"Loja","address":"${home.origin}","online":false}"""
        return """{"computers":[${if (computers > 1) "$one,$two" else one}]}"""
    }

    @After
    fun over() {
        scope.cancel()
        home.close()
    }

    private inline fun <reified T : Step> reached(crossinline holds: (T) -> Boolean = { true }): T =
        runBlocking { withTimeout(PATIENCE_MS) { signing.step.first { it is T && holds(it) } as T } }

    private fun paths(path: String) = site.asked.filter { it.first.endsWith(path) }

    @Test
    fun aWrongPasswordIsSaidAndNothingIsKept() {
        signing.signIn("marina@exemplo.com", "errada")
        val form = reached<Step.Form> { it.problem != null }
        assertEquals(Why.Wrong, (form.problem as Problem.Failed).said.why)
        assertNull(safe.kept)
    }

    @Test
    fun oneServerOpensByItselfAndTheEmailLetsIn() {
        signing.signIn(" marina@exemplo.com ", "certa")
        val wait = reached<Step.Waiting>()
        assertEquals("Casa", wait.computer)
        assertTrue(wait.byMail)
        mailed = true
        reached<Step.Form>()
        val server = entered.single()
        assertEquals("__Host-anarchy-casa=ok", server.cookie)
        assertEquals(1L, server.computer)
        assertEquals("192.168.0.2:443", server.house)
        // The token is what is kept, and the password went to one place, once.
        assertEquals("marina@exemplo.com", safe.kept?.email)
        assertEquals(1, site.asked.count { "certa" in it.second })
    }

    @Test
    fun withTwoTheListIsShownAndCancelGoesBackToIt() {
        computers = 2
        signing.signIn("marina@exemplo.com", "certa")
        val list = reached<Step.Choose>()
        assertEquals(listOf("Casa", "Loja"), list.computers.map { it.label })
        signing.choose(list.computers.first())
        reached<Step.Waiting>()
        signing.cancel()
        reached<Step.Choose> { it.opening == null }
        assertEquals("t", safe.kept?.token)
    }

    @Test
    fun aRefusalGoesBackToThePasswordAndLetsGoOfTheAccount() {
        home.arrival = "refused"
        signing.signIn("marina@exemplo.com", "certa")
        val form = reached<Step.Form> { it.problem != null }
        assertEquals(Problem.Refused, form.problem)
        assertNull(safe.kept)
        assertTrue(entered.isEmpty())
    }

    @Test
    fun cancellingTheOnlyServerLeavesTheAccount() {
        signing.signIn("marina@exemplo.com", "certa")
        reached<Step.Waiting>()
        signing.cancel()
        reached<Step.Form>()
        assertNull(safe.kept)
        runBlocking { withTimeout(PATIENCE_MS) { while (paths("/api/app/sign-out").isEmpty()) kotlinx.coroutines.delay(20) } }
    }

    @Test
    fun theSiteIsFoundAtItsOtherPortAndKept() {
        val elsewhere = Site { request, _ -> if (request.url.port == 4443) 401 to """{"error":"ended"}""" else null }
        var found = ""
        val account = Account("https://site.test", null, "Android test", { found = it }, elsewhere.client)
        val said = account.signIn("marina@exemplo.com", "certa")
        assertEquals(Why.SignedOut, (said as Said.Failed).why)
        assertEquals("https://site.test:4443", found)
        assertEquals("https://site.test:4443", account.at())
        // Where nobody answers as the service, the password never goes.
        assertEquals(listOf("https://site.test:4443/api/app/sign-in"), elsewhere.asked.filter { "certa" in it.second }.map { it.first })
    }

    @Test
    fun theOneThatAnsweredBeforeIsAskedFirst() {
        val both = Site { _, _ -> 200 to """{"computers":[]}""" }
        Account("https://site.test", "https://site.test:4443", "Android test", client = both.client).computers("t")
        assertEquals("https://site.test:4443/api/app/computers", both.asked.first().first)
    }

    @Test
    fun aComputerWithoutEncryptionIsNotOfAServiceThatHasIt() {
        val listing = Site { _, _ -> 200 to """{"computers":[{"id":1,"label":"Casa","address":"http://casa.test"}]}""" }
        val said = Account("https://site.test", null, "Android test", client = listing.client).computers("t")
        assertTrue((said as Said.Got).value.isEmpty())
    }

    @Test
    fun whoIsInSaysThePasswordAgainForOneThingTheHomeAsked() {
        val asked = askedOf("https://site.test:4443/confirm#mark.secret-1.casa.anarchy.test:4443")
        assertEquals("secret-1", asked)
        val answering =
            Site { request, _ ->
                200 to
                    if (request.url.encodedPath == "/api/app/confirm") """{"confirmation":"a.b"}""" else """{"computers":[]}"""
            }
        val said = Account("https://site.test", null, "Android test", client = answering.client).confirm("t", 7, "certa", "secret-1")
        assertEquals("a.b", (said as Said.Got).value)
        assertTrue(
            answering.asked
                .last()
                .second
                .contains(""""of":"secret-1""""),
        )
        assertTrue(
            answering.asked
                .last()
                .second
                .contains(""""id":7"""),
        )
        // What is not a page of confirming asks nothing of the site.
        assertNull(askedOf("https://site.test/sure#mark"))
    }
}
