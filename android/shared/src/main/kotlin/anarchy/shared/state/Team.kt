// What a screen reads: everything the app knows of the team at one moment.
package anarchy.shared.state

import anarchy.shared.contract.Agent
import anarchy.shared.contract.Arrangement
import anarchy.shared.contract.Conversation
import anarchy.shared.contract.Home
import anarchy.shared.contract.Item
import anarchy.shared.contract.Phone
import anarchy.shared.contract.Wire
import anarchy.shared.contract.Workspace
import anarchy.shared.link.LinkState
import kotlinx.serialization.KSerializer
import kotlinx.serialization.builtins.ListSerializer
import kotlinx.serialization.json.JsonElement

internal const val OWNER = "owner"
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
    val order: Arrangement = Arrangement(),
    /** What the pages read, by name, as it came from the server. */
    val read: Map<String, JsonElement> = emptyMap(),
    val writes: List<Write> = emptyList(),
    /** Why the last thing written here was not taken. */
    val denied: String? = null,
    /** The version of the server, as it greeted. */
    val serverVersion: String? = null,
) {
    val me: String get() = workspace?.me?.id ?: OWNER

    /** Whether the server is theirs: what is installed in it is theirs to decide. */
    val owns: Boolean get() = workspace?.me?.role.let { it == null || it == OWNER }

    /** Whether the person takes part: who only looks and a guest do not (`participates` of the web). */
    val participates: Boolean get() = workspace?.me?.role.let { it != "viewer" && it != "guest" }

    /** Whether the person takes care of the people and the bots. */
    val manages: Boolean get() = owns || workspace?.me?.role == "admin"

    /** Whether the person only looks: they read, and neither write, call nor meet. */
    val watches: Boolean get() = workspace?.me?.role == "viewer"

    /** Whoever turned the advanced mode on is offered more. */
    val advanced: Boolean get() = mode?.advanced == true

    /** The order of the person, as they last left it. */
    val arranged: Arrangement get() = order.after(writes)

    /** Whether what is called `id` was written here and has not got there. */
    fun waits(id: String): Boolean =
        writes.any { write ->
            !write.taken && write.command.let { it.key == id || it.fields.toString().contains("\"$id\"") }
        }

    /** Who can still be talked to, the person's assistant first. */
    val bots: List<Agent>
        get() {
            val main = assistantId
            val ranks = arranged.bots.map { it.id }
            return workspace
                ?.agents
                .orEmpty()
                .filterNot { it.removed }
                .inOrder(ranks) { it.id }
                .sortedByDescending { it.id == main }
        }

    private val mode get() = workspace?.modes?.find { it.personId == me }

    val assistantId: String? get() = mode?.assistantId

    /** How the person asked to be called, when they did. */
    val callsMe: String? get() = mode?.callsMe

    val myName: String
        get() =
            home?.callsMe?.takeIf { it.isNotEmpty() }
                ?: mode?.callsMe
                ?: workspace
                    ?.people
                    ?.find { it.id == me }
                    ?.name
                    .orEmpty()

    /** What a page read under `name`, as what it is. */
    fun <T> readAs(
        name: String,
        serializer: KSerializer<T>,
    ): T? = read[name]?.let { Wire.decodeFromJsonElement(serializer, it) }

    /** The things read under these names, with what was just written over them. */
    fun things(vararg names: String): List<Item> =
        names.flatMap { readAs(it, ListSerializer(Item.serializer())).orEmpty() }.after(writes, bots)

    fun agent(id: String): Agent = workspace?.agents?.find { it.id == id } ?: Agent(id = id, name = "")

    /** The name of whoever wrote, when it was not the one looking. Nothing for their own. */
    fun otherPerson(by: String?): String? {
        val who = by ?: OWNER
        return if (who == me) {
            null
        } else {
            workspace
                ?.people
                ?.find { it.id == who }
                ?.name
                ?.takeIf { it.isNotEmpty() }
        }
    }
}

/** The list in the order the person gave it. What they never moved stays after, as it came. */
fun <T> List<T>.inOrder(
    order: List<String>,
    id: (T) -> String,
): List<T> = sortedBy { one -> order.indexOf(id(one)).let { if (it < 0) order.size else it } }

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
