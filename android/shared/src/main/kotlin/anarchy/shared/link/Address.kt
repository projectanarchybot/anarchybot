// The address of the server, as the person typed it or a code showed it.
package anarchy.shared.link

import java.net.URI

sealed interface Address {
    /** `origin` as a browser says it, and `path` with its query, for the link of a pairing. */
    class Good(
        val origin: String,
        val path: String,
    ) : Address {
        val encrypted get() = origin.startsWith("https://")
        val host: String get() = URI(origin).host
        val port: Int get() = URI(origin).port.takeIf { it > 0 } ?: if (encrypted) HTTPS_PORT else HTTP_PORT
    }

    /** Over http and not of the house: whatever is sent there could be read on the way. */
    data object Open : Address

    data object Bad : Address
}

private const val HTTPS_PORT = 443
private const val HTTP_PORT = 80

/** Without a scheme, an address of the house is taken as http and any other as https. */
fun addressOf(written: String): Address {
    val text = written.trim()
    val whole = if ("://" in text) text else "//$text"
    val uri = runCatching { URI(whole) }.getOrNull() ?: return Address.Bad
    val host = uri.host?.lowercase() ?: return Address.Bad
    val scheme = uri.scheme?.lowercase() ?: if (isOfTheHouse(host)) "http" else "https"
    if (uri.userInfo != null || (scheme != "http" && scheme != "https")) return Address.Bad
    if (scheme == "http" && !isOfTheHouse(host)) return Address.Open
    val port = if (uri.port > 0) ":${uri.port}" else ""
    val query = uri.rawQuery?.let { "?$it" }.orEmpty()
    return Address.Good("$scheme://$host$port", uri.rawPath.orEmpty() + query)
}

/** The private ranges, `.local` and this machine: what never leaves the house. */
fun isOfTheHouse(host: String): Boolean {
    val bare = host.removePrefix("[").removeSuffix("]").lowercase()
    if (bare == "localhost" || bare.endsWith(".local") || bare == "::1") return true
    if (':' in bare) return PRIVATE_SIX.any { bare.startsWith(it) }
    val parts = bare.split('.').map { it.toIntOrNull() ?: return false }
    if (parts.size != 4 || parts.any { it !in 0..255 }) return false
    val (first, second) = parts
    return first == 10 || first == 127 || (first == 192 && second == 168) || (first == 172 && second in 16..31)
}

private val PRIVATE_SIX = listOf("fc", "fd", "fe8", "fe9", "fea", "feb")
