package anarchy.shared.state

import anarchy.shared.contract.Workspace

/** A bot done with its answer in a conversation. */
data class Finished(
    val conversationId: String,
    val agentId: String,
)

private fun Workspace.working() =
    live
        .filter { it.activity.state == "working" }
        .map { Finished(it.conversationId, it.activity.agentId) }
        .toSet()

/** Tells each end once, over the states of one server as they come. */
class Endings {
    /** Told as they left the work, with the hour their bot became free still to come. */
    private val unhoured = mutableSetOf<Finished>()

    /**
     * Who was done with an answer between two states. The server joins what changes together, so a
     * quick answer is never seen being made: the hour its bot became free, the one of its
     * conversation, tells of it then. That hour may also come a state after the work is gone, and is
     * then not another end.
     */
    fun of(
        before: Workspace,
        now: Workspace,
    ): Set<Finished> {
        val freed = before.agents.associate { it.id to it.freeSince }
        val agents = now.agents.associateBy { it.id }
        val quick =
            now.conversations.flatMap { conversation ->
                conversation.agentIds
                    .filter { id ->
                        val since = agents[id]?.freeSince
                        since != null && since == conversation.updatedAt && since != freed[id]
                    }.map { Finished(conversation.id, it) }
            }
        val working = now.working()
        val left = before.working() - working
        val ended = left + (quick - working - unhoured)
        val freedNow =
            now.agents
                .filter { it.freeSince != freed[it.id] }
                .map { it.id }
                .toSet()
        unhoured.removeAll { it.agentId in freedNow || it in working }
        unhoured += left.filter { it.agentId !in freedNow }
        return ended
    }
}
