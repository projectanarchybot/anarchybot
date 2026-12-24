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

@Serializable
data class Point(
    val id: String,
    /** `decided`, `task` or `open`, which only the person can decide. */
    val kind: String,
    val text: String = "",
    val agentId: String? = null,
    val options: List<String> = emptyList(),
)

@Serializable
data class Meeting(
    val id: String,
    val title: String = "",
    val state: String = "",
    val speaker: String? = null,
    val points: List<Point> = emptyList(),
    val endedAt: Long? = null,
)
