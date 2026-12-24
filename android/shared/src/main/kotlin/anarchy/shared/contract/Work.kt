// The meetings of the bots and the care of the server.
package anarchy.shared.contract

import kotlinx.serialization.Serializable

@Serializable
data class Trouble(
    val kind: String,
    val name: String? = null,
)

/** How many things of the server are in order, and each that is not. */
@Serializable
data class Checkup(
    val ok: Int = 0,
    val problems: List<Trouble> = emptyList(),
)

/** A code that brings another device in, once. */
@Serializable
data class Pairing(
    val code: String,
)
