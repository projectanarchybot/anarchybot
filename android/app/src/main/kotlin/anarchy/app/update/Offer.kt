// What the server says of the app it keeps for this one (crates/server/src/updating/apk.rs), and
// which of two versions is the newer.
package anarchy.app.update

import anarchy.shared.contract.Wire
import kotlinx.serialization.Serializable

/** One thing a version brought, in the words it was released with. */
@Serializable
data class ChangeNote(
    val icon: String = "",
    val title: String,
    val text: String = "",
)

@Serializable
data class Changes(
    val pt: List<ChangeNote> = emptyList(),
    val en: List<ChangeNote> = emptyList(),
) {
    /** In the language of the person, or in the other: words in one are better than none. */
    fun said(language: String): List<ChangeNote> = if (language.startsWith("pt")) pt.ifEmpty { en } else en.ifEmpty { pt }
}

@Serializable
data class Offer(
    /** Of the app, which is that of the server. */
    val version: String,
    val bytes: Long,
    val sha256: String,
    val changes: Changes = Changes(),
    /** A later version of the server that it knows of. */
    val newer: String? = null,
)

fun offerOf(said: String): Offer? = runCatching { Wire.decodeFromString(Offer.serializer(), said) }.getOrNull()

/** `1.2.3` against `1.2.0`. What is not three numbers is never newer. */
fun isNewer(
    found: String,
    mine: String,
): Boolean {
    fun numbers(version: String) = version.split('.').map { it.toIntOrNull() }.takeIf { it.size == 3 && null !in it }
    val (one, other) = (numbers(found) ?: return false) to (numbers(mine) ?: return false)
    val at = one.indices.firstOrNull { one[it] != other[it] } ?: return false
    return requireNotNull(one[at]) > requireNotNull(other[at])
}
