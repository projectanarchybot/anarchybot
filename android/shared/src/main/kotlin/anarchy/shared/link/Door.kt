// Coming in, asking whether one is still in, and sending files: what goes apart from the socket.
package anarchy.shared.link

import anarchy.shared.contract.Wire
import anarchy.shared.voice.light
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.JsonPrimitive
import kotlinx.serialization.json.contentOrNull
import okhttp3.Call
import okhttp3.Headers
import okhttp3.MediaType.Companion.toMediaType
import okhttp3.OkHttpClient
import okhttp3.Request
import okhttp3.RequestBody
import okhttp3.RequestBody.Companion.toRequestBody
import okhttp3.Response
import java.io.File
import java.io.IOException
import java.util.concurrent.TimeUnit

sealed interface Entry {
    class In(
        val server: Server,
    ) : Entry

    data object Wrong : Entry

    class Locked(
        val seconds: Long,
    ) : Entry

    data object Unreachable : Entry
}

/** How who came with a ticket of the account stands at the door of a home (docs/line.md). */
sealed interface Standing {
    class In(
        val server: Server,
    ) : Standing

    /** `held` proves who waits. `byMail`: the site may be asked for the e-mail that lets them in. */
    class Waits(
        val held: String,
        val computer: String,
        val byMail: Boolean,
    ) : Standing

    data object Refused : Standing

    /** Nobody waits: the ticket was not good, or the wait is over. */
    data object Over : Standing

    data object Unreachable : Standing
}

private const val PING_SECONDS = 30L
private const val CODE_REJECTED = 401

/** The statuses of what was done. */
private val DONE = 200..299
private const val IN = 204
private const val TOO_MANY = 429

/** The server may first bring the app from where versions are published. */
private const val APP_WAIT_MINUTES = 10L
private val JSON = "application/json".toMediaType()

class Door(
    /** Said to the server, which lists the device by it. */
    private val device: String,
    private val print: String? = null,
    /** The way to the home in its own network, when the account says one. */
    val near: Near? = null,
) {
    // Made at the first use, away from the screen: reading what the system trusts holds the first frame.
    val client: OkHttpClient by lazy {
        OkHttpClient
            .Builder()
            .trusting(print)
            .apply {
                near?.let {
                    socketFactory(it.sockets)
                    dns(it.dns)
                }
            }.followRedirects(false)
            .followSslRedirects(false)
            .pingInterval(PING_SECONDS, TimeUnit.SECONDS)
            .addInterceptor { chain ->
                chain.proceed(
                    chain
                        .request()
                        .newBuilder()
                        .header("User-Agent", device)
                        .build(),
                )
            }.build()
    }

    fun request(
        origin: String,
        path: String,
    ): Request.Builder = Request.Builder().url("$origin$path").header("Origin", origin)

    /** What proves who asks, for whoever fetches from the server by another client. */
    fun proof(server: Server): Map<String, String> = mapOf("Origin" to server.origin, "Cookie" to server.cookie)

    private fun headers(server: Server) = Headers.headersOf("Origin", server.origin, "Cookie", server.cookie)

    fun request(
        server: Server,
        path: String,
    ): Request.Builder = Request.Builder().url("${server.origin}$path").headers(headers(server))

    /** With the six digits the program shows. */
    fun enter(
        origin: String,
        code: String,
    ): Entry = knock(origin, request(origin, "/session").post(codeBody(code)))

    /** Brings the ticket of the account to the home, which says at once how its bearer stands. */
    fun arrive(
        server: Server,
        ticket: String,
    ): Standing {
        val body = """{"ticket":${JsonPrimitive(ticket)}}""".toRequestBody(JSON)
        return standing(server, request(server.origin, "/enter").post(body), held = null)
    }

    /** Asks again how who waits stands. */
    fun stands(
        server: Server,
        held: String,
    ): Standing = standing(server, request(server.origin, "/session").header("Cookie", held), held)

    /**
     * Brings the ticket and then the code of who is already in, which lets this one in at once: the
     * watch, brought by the phone, with nobody asked.
     */
    fun bring(
        server: Server,
        ticket: String,
        code: String,
    ): Entry =
        try {
            val arrival = request(server.origin, "/enter?ticket=$ticket").build()
            val held = client.newCall(arrival).execute().use { arrivalOf(it) }
            if (held == null) {
                Entry.Unreachable
            } else {
                knock(
                    server.origin,
                    request(server.origin, "/session").header("Cookie", held).post(codeBody(code)),
                )
            }
        } catch (_: IOException) {
            Entry.Unreachable
        }

    private fun standing(
        server: Server,
        request: Request.Builder,
        held: String?,
    ): Standing =
        try {
            client.newCall(request.build()).execute().use { reply ->
                val cookie = cookieOf(reply)
                when {
                    reply.code == IN && cookie != null -> Standing.In(server.copy(cookie = cookie))
                    reply.code == CODE_REJECTED -> atTheDoor(reply, arrivalOf(reply) ?: held)
                    else -> Standing.Unreachable
                }
            }
        } catch (_: IOException) {
            Standing.Unreachable
        }

    private fun atTheDoor(
        reply: Response,
        held: String?,
    ): Standing {
        val said = runCatching { Wire.parseToJsonElement(reply.body.string()) as JsonObject }.getOrNull()

        fun text(name: String) = (said?.get(name) as? JsonPrimitive)?.contentOrNull
        return when (text("arrival")) {
            "refused" -> Standing.Refused
            "waiting" -> held?.let { Standing.Waits(it, text("computer").orEmpty(), text("sure") != null) } ?: Standing.Over
            "none" -> Standing.Over
            else -> Standing.Unreachable
        }
    }

    private fun arrivalOf(reply: Response): String? = cookies(reply).firstOrNull { "-arrival-" in it && !it.endsWith('=') }

    private fun codeBody(code: String) = """{"code":"${code.filter(Char::isDigit)}"}""".toRequestBody(JSON)

    private fun knock(
        origin: String,
        request: Request.Builder,
    ): Entry =
        try {
            client.newCall(request.build()).execute().use { reply ->
                val cookie = cookieOf(reply)
                when {
                    cookie != null -> Entry.In(Server(origin, cookie, print))
                    reply.code == CODE_REJECTED -> Entry.Wrong
                    reply.code == TOO_MANY -> Entry.Locked(reply.header("Retry-After")?.toLongOrNull() ?: 60)
                    else -> Entry.Unreachable
                }
            }
        } catch (_: IOException) {
            Entry.Unreachable
        }

    private fun cookies(reply: Response) =
        reply.headers("Set-Cookie").map { it.substringBefore(';') }.filter { it.removePrefix("__Host-").startsWith("anarchy") }

    /** The cookie of a device: by the name of the account it comes beside that of the arrival, being cleared. */
    private fun cookieOf(reply: Response): String? = cookies(reply).firstOrNull { "-arrival-" !in it }

    /** What the server says of the app of its version, or nothing when it has none to say. */
    fun appOffer(server: Server): String? =
        try {
            fetch(server, "/app/android").execute().use { reply -> reply.takeIf { it.isSuccessful }?.body?.string() }
        } catch (_: IOException) {
            null
        }

    /** Where `/oauth/go` sends whoever is in, or nothing when it did not. */
    fun signInPage(
        server: Server,
        path: String,
    ): String? =
        try {
            // Told that the app is who goes, the server hands the way back to it.
            fetch(server, "$path&app=1").execute().use { reply -> reply.header("Location").takeIf { reply.isRedirect } }
        } catch (_: IOException) {
            null
        }

    /** The app of the server's version, to be read as it arrives. */
    fun appFile(server: Server): Call =
        client
            .newBuilder()
            .readTimeout(APP_WAIT_MINUTES, TimeUnit.MINUTES)
            .build()
            .newCall(request(server, "/app/android/apk").build())

    /** Asks the server to update itself. The status, or nothing when it never got there. */
    fun askUpdate(server: Server): Int? = post(server, "/program/update", emptyMap(), ByteArray(0).toRequestBody())?.first

    /** Whether the server says this cookie is no longer good. Unreachable says nothing of it. */
    fun lockedOut(server: Server): Boolean =
        try {
            client.newCall(request(server, "/session").build()).execute().use { it.code == CODE_REJECTED }
        } catch (_: IOException) {
            false
        }

    /**
     * A recording to be written down, kept as the voice of `messageId` when a conversation is named.
     * What the server answered, or nothing when it did not.
     */
    fun hear(
        server: Server,
        recording: ByteArray,
        conversationId: String?,
        messageId: String?,
    ): String? {
        val named =
            buildMap {
                put("name", "gravacao.wav")
                conversationId?.let { put("conversation", it) }
                messageId?.let { put("message", it) }
            }
        val opus = light(recording)
        var answer = opus?.let { post(server, "/hear", named, it.toRequestBody()) }
        // A server from before takes only the WAV. One that was not reached is not tried again.
        if (opus == null || (answer != null && answer.first !in DONE)) {
            answer = post(server, "/hear", named, recording.toRequestBody())
        }
        return answer?.takeIf { it.first in DONE }?.second
    }

    /** What is read as it arrives, as a sound: the caller runs it, and may give it up. */
    fun fetch(
        server: Server,
        path: String,
    ): Call = client.newCall(request(server, path).build())

    /** A file of a conversation. The status, or nothing when it never got there. */
    fun upload(
        server: Server,
        conversationId: String,
        name: String,
        body: RequestBody,
    ): Int? = post(server, "/files", mapOf("conversation" to conversationId, "name" to name), body)?.first

    /** The photo for the background of the person, with the colour of the menu over it. The status. */
    fun keepBackground(
        server: Server,
        photo: ByteArray,
        color: String,
    ): Int? = post(server, "/background", mapOf("color" to color), photo.toRequestBody())?.first

    /** A file the person keeps as a document of theirs: the status and what was answered. */
    fun keepDocument(
        server: Server,
        name: String,
        body: RequestBody,
    ): Pair<Int, String>? = post(server, "/documents", mapOf("name" to name), body)

    /** A file that comes with a skill of a file of bots, kept before the bots are accepted. */
    fun keepSkillFile(
        server: Server,
        name: String,
        body: RequestBody,
    ): Pair<Int, String>? = post(server, "/skill-files", mapOf("name" to name), body)

    private fun post(
        server: Server,
        path: String,
        parameters: Map<String, String>,
        body: RequestBody,
    ): Pair<Int, String>? {
        val url = request(server, path).build().url.newBuilder()
        parameters.forEach { (key, value) -> url.addQueryParameter(key, value) }
        return try {
            client
                .newCall(request(server, path).url(url.build()).post(body).build())
                .execute()
                .use { it.code to it.body.string() }
        } catch (_: IOException) {
            null
        }
    }

    /** What a path serves, written into `into`. Whether all of it arrived. */
    fun download(
        server: Server,
        path: String,
        into: File,
    ): Boolean =
        try {
            fetch(server, path).execute().use { answer ->
                answer.isSuccessful && into.outputStream().use { answer.body.byteStream().copyTo(it) } >= 0
            }
        } catch (_: IOException) {
            false
        }
}
