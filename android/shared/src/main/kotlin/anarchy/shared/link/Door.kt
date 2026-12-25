// Coming in, asking whether one is still in, and sending files: what goes apart from the socket.
package anarchy.shared.link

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
import javax.net.ssl.SSLHandshakeException
import javax.net.ssl.SSLPeerUnverifiedException

/** The server the app is in, and what proves it: the cookie the server gave. */
data class Server(
    val origin: String,
    val cookie: String,
    val print: String? = null,
)

sealed interface Entry {
    class In(
        val server: Server,
    ) : Entry

    data object Wrong : Entry

    class Locked(
        val seconds: Long,
    ) : Entry

    data object Unreachable : Entry

    /** The certificate is not one the system knows. */
    class Unknown(
        val print: String,
    ) : Entry
}

private const val PING_SECONDS = 30L
private const val CODE_REJECTED = 401
private const val TOO_MANY = 429

/** The server may first bring the app from where versions are published. */
private const val APP_WAIT_MINUTES = 10L
private val JSON = "application/json".toMediaType()

class Door(
    /** Said to the server, which lists the device by it. */
    private val device: String,
    private val print: String? = null,
) {
    // Made at the first use, away from the screen: reading what the system trusts holds the first frame.
    val client: OkHttpClient by lazy {
        OkHttpClient
            .Builder()
            .trusting(print)
            .followRedirects(false)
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
        address: Address.Good,
        code: String,
    ): Entry = knock(address, request(address.origin, "/session").post("""{"code":"${code.filter(Char::isDigit)}"}""".toRequestBody(JSON)))

    /** With the link of "Entrar em outro aparelho", which its drawing carries. */
    fun follow(address: Address.Good): Entry = knock(address, request(address.origin, address.path))

    private fun knock(
        address: Address.Good,
        request: Request.Builder,
    ): Entry =
        try {
            client.newCall(request.build()).execute().use { reply ->
                val cookie = cookieOf(reply)
                when {
                    cookie != null -> Entry.In(Server(address.origin, cookie, print))
                    reply.code == CODE_REJECTED -> Entry.Wrong
                    reply.code == TOO_MANY -> Entry.Locked(reply.header("Retry-After")?.toLongOrNull() ?: 60)
                    else -> Entry.Unreachable
                }
            }
        } catch (error: IOException) {
            unknown(address, error)
        }

    private fun unknown(
        address: Address.Good,
        error: IOException,
    ): Entry {
        val refused = error is SSLHandshakeException || error is SSLPeerUnverifiedException
        val shown = if (refused && print == null) certificatePrint(address) else null
        return shown?.let(Entry::Unknown) ?: Entry.Unreachable
    }

    private fun cookieOf(reply: Response): String? =
        reply
            .headers("Set-Cookie")
            .map { it.substringBefore(';') }
            .firstOrNull { it.startsWith("anarchy") }

    /** What the server says of the app of its version, or nothing when it has none to say. */
    fun appOffer(server: Server): String? =
        try {
            fetch(server, "/app/android").execute().use { reply -> reply.takeIf { it.isSuccessful }?.body?.string() }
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
        val url =
            request(server, "/hear")
                .build()
                .url
                .newBuilder()
                .addQueryParameter("name", "gravacao.wav")
        conversationId?.let { url.addQueryParameter("conversation", it) }
        messageId?.let { url.addQueryParameter("message", it) }
        return try {
            client
                .newCall(request(server, "/hear").url(url.build()).post(recording.toRequestBody()).build())
                .execute()
                .use { reply -> reply.takeIf { it.isSuccessful }?.body?.string() }
        } catch (_: IOException) {
            null
        }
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
