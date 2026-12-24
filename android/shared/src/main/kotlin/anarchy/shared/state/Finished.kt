package anarchy.shared.state

import anarchy.shared.contract.Workspace

/** A bot in a conversation. */
data class Place(
    val conversationId: String,
    val agentId: String,
)

private fun Workspace.working() =
    live
        .filter { it.activity.state == "working" }
        .map { Place(it.conversationId, it.activity.agentId) }
        .toSet()

/**
 * Who was done with an answer between two states. The server joins what changes together, so a quick
 * answer is never seen being made: the hour its bot became free, the one of its conversation, tells
 * of it then.
 */
fun finished(
    before: Workspace,
    now: Workspace,
): Set<Place> {
    val freed = before.agents.associate { it.id to it.freeSince }
    val agents = now.agents.associateBy { it.id }
    val quick =
        now.conversations.flatMap { conversation ->
            conversation.agentIds
                .filter { id ->
                    val since = agents[id]?.freeSince
                    since != null && since == conversation.updatedAt && since != freed[id]
                }.map { Place(conversation.id, it) }
        }
    return before.working() + quick - now.working()
}
