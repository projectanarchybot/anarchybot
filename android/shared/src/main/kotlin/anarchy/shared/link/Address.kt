// What never leaves the house.
package anarchy.shared.link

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
