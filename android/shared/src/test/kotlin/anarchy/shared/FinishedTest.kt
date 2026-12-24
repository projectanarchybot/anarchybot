package anarchy.shared

import anarchy.shared.contract.Activity
import anarchy.shared.contract.Agent
import anarchy.shared.contract.ConversationSummary
import anarchy.shared.contract.Live
import anarchy.shared.contract.Workspace
import anarchy.shared.state.Finished
import anarchy.shared.state.finished
import org.junit.Assert.assertEquals
import org.junit.Test

class FinishedTest {
    private val bot = Finished("c", "b")

    private fun team(
        freeSince: Long?,
        updatedAt: Long,
        working: Boolean = false,
    ) = Workspace(
        agents = listOf(Agent(id = "b", name = "Nina", freeSince = freeSince)),
        conversations =
            listOf(
                ConversationSummary(id = "c", agentIds = listOf("b"), updatedAt = updatedAt),
                ConversationSummary(id = "d", agentIds = listOf("b"), updatedAt = 1),
            ),
        live = if (working) listOf(Live("c", Activity(agentId = "b", state = "working"))) else emptyList(),
    )

    @Test
    fun aBotSeenAtWorkAndNoMoreIsDone() {
        assertEquals(setOf(bot), finished(team(5, 7, working = true), team(9, 9)))
    }

    @Test
    fun anAnswerTooQuickToBeSeenIsDoneToo() {
        assertEquals(setOf(bot), finished(team(5, 5), team(9, 9)))
        assertEquals(setOf(bot), finished(team(null, 5), team(9, 9)))
    }

    @Test
    fun whatThePersonSaysAndWhatGoesOnAreNotAnEnd() {
        assertEquals(emptySet<Finished>(), finished(team(5, 5), team(5, 8)))
        assertEquals(emptySet<Finished>(), finished(team(5, 5), team(5, 8, working = true)))
        assertEquals(emptySet<Finished>(), finished(team(5, 5, working = true), team(9, 9, working = true)))
        assertEquals(emptySet<Finished>(), finished(team(9, 9), team(9, 9)))
    }
}
