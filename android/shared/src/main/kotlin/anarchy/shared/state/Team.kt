// What a screen reads: everything the app knows of the team at one moment.
package anarchy.shared.state

import anarchy.shared.contract.Agent
import anarchy.shared.contract.Conversation
import anarchy.shared.contract.Home
import anarchy.shared.contract.Phone
import anarchy.shared.contract.Workspace
import anarchy.shared.link.LinkState

private const val OWNER = "owner"
private const val JUST_DONE_MS = 600_000L

/** A file on its way, or one the server did not take. */
data class Sending(
    val conversationId: String,
    val name: String,
    val failed: String? = null,
)

data class TeamState(
    val link: LinkState = LinkState.Connecting,
    val workspace: Workspace? = null,
    val home: Home? = null,
    val conversations: Map<String, Conversation> = emptyMap(),
    /** Messages written here that the server has not taken. */
    val queued: Set<String> = emptySet(),
    /** Why the last message of a conversation did not go, and what it said. */
    val refused: Map<String, Pair<String, String>> = emptyMap(),
    val sending: List<Sending> = emptyList(),
    val phone: Phone = Phone(),
) {
    val me: String get() = workspace?.me?.id ?: OWNER

    /** A viewer reads, and neither writes, calls nor meets. */
    val participates: Boolean get() = workspace?.me?.role != "viewer"

    /** Who can still be talked to, the person's assistant first. */
    val bots: List<Agent>
        get() {
            val main = assistantId
            return workspace
                ?.agents
                .orEmpty()
                .filterNot { it.removed }
                .sortedByDescending { it.id == main }
        }

    private val mode get() = workspace?.modes?.find { it.personId == me }

    val assistantId: String? get() = mode?.assistantId

    val myName: String
        get() =
            home?.callsMe?.takeIf { it.isNotEmpty() }
                ?: mode?.callsMe
                ?: workspace
                    ?.people
                    ?.find { it.id == me }
                    ?.name
                    .orEmpty()

    fun agent(id: String): Agent = workspace?.agents?.find { it.id == id } ?: Agent(id = id, name = "")
}

/** What a bot is doing, of all there is to say the one that matters most. As web/src/lib/state.ts. */
fun TeamState.stateOf(
    agentId: String,
    now: Long,
): String {
    val workspace = workspace ?: return "resting"
    if (workspace.requests.any { it.agentId == agentId }) return "waiting"
    val working = workspace.live.map { it.activity }.find { it.agentId == agentId && it.state == "working" }
    if (working != null) return if (working.step != null || working.writing) "working" else "thinking"
    val freeSince = agent(agentId).freeSince
    if (freeSince != null && now - freeSince < JUST_DONE_MS) return "done"
    return if (assistantId == agentId) "listening" else "resting"
}
