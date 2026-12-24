package anarchy.shared

import anarchy.shared.contract.Activity
import anarchy.shared.contract.Agent
import anarchy.shared.contract.ConversationSummary
import anarchy.shared.contract.Live
import anarchy.shared.contract.Workspace
import anarchy.shared.state.Endings
import anarchy.shared.state.Finished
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
        assertEquals(setOf(bot), Endings().of(team(5, 7, working = true), team(9, 9)))
    }

    @Test
    fun anAnswerTooQuickToBeSeenIsDoneToo() {
        assertEquals(setOf(bot), Endings().of(team(5, 5), team(9, 9)))
        assertEquals(setOf(bot), Endings().of(team(null, 5), team(9, 9)))
    }

    @Test
    fun whatThePersonSaysAndWhatGoesOnAreNotAnEnd() {
        assertEquals(emptySet<Finished>(), Endings().of(team(5, 5), team(5, 8)))
        assertEquals(emptySet<Finished>(), Endings().of(team(5, 5), team(5, 8, working = true)))
        assertEquals(emptySet<Finished>(), Endings().of(team(5, 5, working = true), team(9, 9, working = true)))
        assertEquals(emptySet<Finished>(), Endings().of(team(9, 9), team(9, 9)))
    }

    /** The work may be gone from one state and the hour come only in the next: one end, not two. */
    @Test
    fun theHourThatComesLaterIsNotAnotherEnd() {
        val endings = Endings()
        assertEquals(setOf(bot), endings.of(team(5, 7, working = true), team(5, 7)))
        assertEquals(emptySet<Finished>(), endings.of(team(5, 7), team(9, 9)))
        // The next answer, too quick to be seen, is told as any other.
        assertEquals(setOf(bot), endings.of(team(9, 9), team(12, 12)))
    }
}
