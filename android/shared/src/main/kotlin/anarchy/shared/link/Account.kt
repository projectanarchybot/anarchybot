// The site of the accounts, as the apps speak to it (docs/line.md): JSON over HTTPS, no cookies, and
// a token in the place of the password, which goes there once and is never kept.
package anarchy.shared.link

import anarchy.shared.contract.Wire
import kotlinx.serialization.Serializable
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.JsonObjectBuilder
import kotlinx.serialization.json.JsonPrimitive
import kotlinx.serialization.json.booleanOrNull
import kotlinx.serialization.json.buildJsonObject
import kotlinx.serialization.json.contentOrNull
import kotlinx.serialization.json.decodeFromJsonElement
import kotlinx.serialization.json.longOrNull
import kotlinx.serialization.json.put
import okhttp3.MediaType.Companion.toMediaType
import okhttp3.OkHttpClient
import okhttp3.Request
import okhttp3.RequestBody.Companion.toRequestBody
import java.io.IOException
import java.util.concurrent.TimeUnit

private const val PATIENCE_SECONDS = 20L

/** The port of the site where the usual one is of other sites. */
private const val OTHER_PORT = 4443
private val JSON = "application/json".toMediaType()

/** A computer of the account. `address` is `https://name`, with the port when it is not 443. */
@Serializable
data class Computer(
    val id: Long,
    val label: String,
    val address: String,
    val online: Boolean = false,
    /** When it was last there, in milliseconds since 1970. */
    val seenAt: Long? = null,
    /** Where it is in its own network, as `host:port`. */
    val house: String? = null,
)

/** What the site answered, or why it did not do what was asked. */
sealed interface Said<out T> {
    class Got<T>(
        val value: T,
    ) : Said<T>

    class Failed(
        val why: Why,
        /** Seconds to wait, when there were too many tries. */
        val wait: Long = 0,
    ) : Said<Nothing>
}

enum class Why { Wrong, Unverified, TooMany, SignedOut, Away, Closed, Offline }

/** What the e-mail said: `ticket` once the person said it is them. */
class Sure(
    val ticket: String?,
)

/**
 * What a home wants confirmed, from the page of the site it sends to (docs/line.md, "The person,
 * again"): `/confirm#<mark>.<challenge>.<back>`.
 */
fun askedOf(page: String): String? =
    page
        .substringAfter("/confirm#", "")
        .split('.')
        .getOrNull(1)
        ?.ifEmpty { null }

/**
 * `site` is `https://<domain>`, where nothing is typed: the port is found. `before` is where it
 * last answered, and `found` keeps where it does now.
 */
class Account(
    private val site: String,
    before: String?,
    private val device: String,
    private val found: (String) -> Unit = {},
    private val client: OkHttpClient =
        OkHttpClient
            .Builder()
            .followRedirects(false)
            .followSslRedirects(false)
            .callTimeout(PATIENCE_SECONDS, TimeUnit.SECONDS)
            .build(),
) {
    private val places =
        listOfNotNull(site, "$site:$OTHER_PORT".takeIf { site.startsWith("https://") })
            .sortedByDescending { it == before }

    @Volatile private var answered: String? = null

    /** Where the accounts are: the pages of the site are opened there. */
    fun at(): String = answered ?: places.first()

    fun signIn(
        email: String,
        password: String,
    ): Said<String> =
        ask(
            "/api/app/sign-in",
            null,
            body = {
                put("email", email.trim())
                put("password", password)
                put("device", device)
            },
        ) { it.text("token") }

    fun signOut(token: String) {
        ask("/api/app/sign-out", token, body = {}) { }
    }

    fun computers(token: String): Said<List<Computer>> =
        ask("/api/app/computers", token) { answer ->
            val listed = answer["computers"]?.let { Wire.decodeFromJsonElement<List<Computer>>(it) }
            // The ticket and the cookie go nowhere unencrypted, whatever the list says.
            listed?.filter { it.address.startsWith("https://") || !site.startsWith("https://") }
        }

    fun ticket(
        token: String,
        computer: Long,
    ): Said<String> = ask("/api/app/ticket", token, body = { put("id", computer) }) { it.text("ticket") }

    /** Says with the password that it is them, for what a home asked as `of`. Good for a minute. */
    fun confirm(
        token: String,
        computer: Long,
        password: String,
        of: String,
    ): Said<String> =
        ask(
            "/api/app/confirm",
            token,
            body = {
                put("id", computer)
                put("password", password)
                put("of", of)
            },
        ) { it.text("confirmation") }

    /** The first asking sends the e-mail. */
    fun sure(
        token: String,
        computer: Long,
    ): Said<Sure> =
        ask("/api/app/sure", token, body = { put("id", computer) }) { answer ->
            val ticket = answer.text("ticket")
            val waits = (answer["waits"] as? JsonPrimitive)?.booleanOrNull == true
            Sure(ticket).takeIf { ticket != null || waits }
        }

    private fun <T : Any> ask(
        path: String,
        token: String?,
        body: (JsonObjectBuilder.() -> Unit)? = null,
        read: (JsonObject) -> T?,
    ): Said<T> {
        // The password goes only where the service was seen to answer.
        val where = answered ?: find() ?: return Said.Failed(Why.Offline)
        val request = Request.Builder().url("$where$path")
        token?.let { request.header("Authorization", "Bearer $it") }
        body?.let { request.post(buildJsonObject(it).toString().toRequestBody(JSON)) }
        val (status, answer) =
            send(request.build()) ?: run {
                answered = null
                return Said.Failed(Why.Offline)
            }
        if (status in 200..299) {
            val value = runCatching { read(answer) }.getOrNull()
            return value?.let { Said.Got(it) } ?: Said.Failed(Why.Offline)
        }
        return failed(status, answer)
    }

    private fun failed(
        status: Int,
        answer: JsonObject,
    ): Said.Failed {
        val why =
            when (answer.text("error")) {
                "wrong" -> Why.Wrong
                "unverified" -> Why.Unverified
                "tooMany" -> Why.TooMany
                // Signed out, or the computer is no longer of the account.
                "ended" -> if (status == 401) Why.SignedOut else Why.Away
                "away" -> Why.Away
                "blocked", "unpaid" -> Why.Closed
                else -> Why.Offline
            }
        return Said.Failed(why, (answer["retryAfter"] as? JsonPrimitive)?.longOrNull ?: 0)
    }

    /** The first of the places where what answers is the service, asked without saying who asks. */
    private fun find(): String? {
        val place =
            places.firstOrNull { place ->
                val asked = send(Request.Builder().url("$place/api/app/computers").build())?.second
                asked != null && (asked.text("error") != null || asked["computers"] != null)
            }
        place?.let {
            answered = it
            found(it)
        }
        return place
    }

    /** The status and what was answered, or nothing when nobody answered in JSON. */
    private fun send(request: Request): Pair<Int, JsonObject>? =
        try {
            client.newCall(request).execute().use { reply ->
                val text = reply.body.string()
                val answer = runCatching { Wire.parseToJsonElement(text) as JsonObject }.getOrNull()
                when {
                    answer != null -> reply.code to answer
                    reply.code == 204 -> reply.code to JsonObject(emptyMap())
                    else -> null
                }
            }
        } catch (_: IOException) {
            null
        }

    private fun JsonObject.text(name: String): String? = (this[name] as? JsonPrimitive)?.contentOrNull
}
