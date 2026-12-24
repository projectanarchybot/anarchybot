// What the bots know of the person, as the page "about" reads it (crates/store: facts, proposals,
// tidying and documents).
package anarchy.shared.contract

import kotlinx.serialization.Serializable

@Serializable
data class FactSource(
    val id: String,
    val title: String = "",
)

/** What a sentence said before its latest change, and between when. */
@Serializable
data class Former(
    val text: String,
    val since: Long = 0,
    val until: Long = 0,
)

/** A sentence the bots know about the person. */
@Serializable
data class Fact(
    val id: String,
    val agentId: String = "",
    val text: String,
    val subject: String = "other",
    val origin: String = "told",
    /** The person said or accepted it. Otherwise a bot only supposed it. */
    val confirmed: Boolean = false,
    val pinned: Boolean = false,
    val at: Long = 0,
    val usedAt: Long = 0,
    val conversation: FactSource? = null,
    val former: Former? = null,
)

/** A note that waits for a yes: a sentence, or the change of a page, which has a title. */
@Serializable
data class Proposal(
    val id: String,
    val agentId: String = "",
    val at: Long = 0,
    val title: String? = null,
    val text: String = "",
    val subject: String = "other",
    val origin: String = "told",
)

@Serializable
data class MemoryOverview(
    val proposals: List<Proposal> = emptyList(),
)

/** One of the two sentences of a finding. One of instructions has no note. */
@Serializable
data class Side(
    val text: String,
    val noteId: String? = null,
    val agentId: String = "",
    val origin: String? = null,
    val at: Long? = null,
)

/** What repeats (`repeat`) or clashes (`clash`) among what is kept. */
@Serializable
data class Finding(
    val id: String,
    val kind: String,
    val one: Side,
    val other: Side,
)

@Serializable
data class Findings(
    val list: List<Finding> = emptyList(),
)

/** The file of a document the person keeps, served at `/documents/{itemId}`. */
@Serializable
data class KeptFile(
    val itemId: String,
    val name: String = "",
    val extension: String = "",
    val kind: String = "",
    val bytes: Long = 0,
)
