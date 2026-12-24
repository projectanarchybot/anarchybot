// The ways of a flow, with the cases of the tests of the web (web/src/flows/path.test.ts).
package anarchy.shared

import anarchy.shared.contract.PathStep
import anarchy.shared.contract.Way
import anarchy.shared.things.addStep
import anarchy.shared.things.addWay
import anarchy.shared.things.removeStep
import anarchy.shared.things.removeWay
import anarchy.shared.things.spelled
import anarchy.shared.things.swapSteps
import anarchy.shared.things.written
import org.junit.Assert.assertEquals
import org.junit.Test

private fun step(
    task: String,
    ways: List<Way>? = null,
) = PathStep(agentId = "nina", task = task, ways = ways)

private val line = listOf(step("um"), step("dois"), step("três"))
private val fork =
    spelled(
        listOf(
            step("um", listOf(Way(1, "a"), Way(2, "b"))),
            step("dois", listOf(Way(3))),
            step("três"),
            step("fim"),
        ),
    )

private fun tasks(steps: List<PathStep>) = steps.map { it.task }

private fun targets(steps: List<PathStep>) = steps.map { one -> one.ways.orEmpty().map { it.to } }

class PathTest {
    @Test
    fun aLineSaysNothingOfItsWays() {
        assertEquals(line, written(spelled(line)))
    }

    @Test
    fun aStepAndAWayAreAddedWhereTheyWereAsked() {
        val added = addStep(spelled(line), 0, step("meio"))
        assertEquals(listOf("um", "meio", "dois", "três"), tasks(added))
        assertEquals(listOf(listOf(1), listOf(2), listOf(3), emptyList()), targets(added))
        val forked = addWay(spelled(line), 0, step("outro"))
        assertEquals(listOf("um", "dois", "outro", "três"), tasks(forked))
        assertEquals(listOf(listOf(1, 2), listOf(3), listOf(3), emptyList()), targets(forked))
    }

    @Test
    fun whatIsTakenOutLeavesTheRestLeadingWhereItDid() {
        assertEquals(listOf(listOf(1), emptyList()), targets(removeStep(spelled(line), 1)))
        val removed = removeStep(fork, 1)
        assertEquals(listOf(Way(2, "a"), Way(1, "b")), removed.first().ways)
        assertEquals(listOf(listOf(2, 1), listOf(2), emptyList()), targets(removed))
        val cut = removeWay(fork, 0, 1)
        assertEquals(listOf("um", "dois", "fim"), tasks(cut))
        assertEquals(listOf(listOf(1), listOf(2), emptyList()), targets(cut))
        val swapped = swapSteps(spelled(line), 0, 2)
        assertEquals(listOf("três", "dois", "um"), tasks(swapped))
        assertEquals(listOf(listOf(1), listOf(2), emptyList()), targets(swapped))
    }
}
