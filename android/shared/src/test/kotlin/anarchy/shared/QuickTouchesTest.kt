// Two things done one right after the other, before the server answers the first: neither is lost.
package anarchy.shared

import anarchy.shared.contract.Commands
import anarchy.shared.glance.Act
import anarchy.shared.glance.Deed
import anarchy.shared.glance.Pending
import anarchy.shared.glance.pressed
import anarchy.shared.link.Door
import anarchy.shared.link.Server
import anarchy.shared.state.Sent
import anarchy.shared.state.Session
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import org.junit.Assert.assertEquals
import org.junit.Test

private fun press(
    vararg acts: Act,
    person: String = "owner",
    before: List<Pending> = emptyList(),
) = acts.fold(before) { waiting, act -> waiting.pressed(Pending("home", person, act, 0)) }

class QuickTouchesTest {
    private val done = Act(Deed.Done, "t", "task", 1)
    private val undone = done.copy(deed = Deed.Undone)

    @Test
    fun markedUnmarkedAndMarkedAgainOnAWidgetStaysMarked() {
        assertEquals(listOf(done), press(done, undone, done).map { it.act })
        assertEquals(listOf(undone), press(done, undone).map { it.act })
    }

    @Test
    fun onAWidgetThePressOfOneThingOrPersonLeavesTheOthers() {
        val other = done.copy(target = "u")
        val dose = Act(Deed.Done, "m", "medicine", 1, "08:00")
        val waiting = press(done, done, other, dose, dose.copy(at = "22:00"))
        assertEquals(listOf(done, other, dose, dose.copy(at = "22:00")), waiting.map { it.act })
        assertEquals(5, press(undone, person = "guest", before = waiting).size)
    }

    @Test
    fun marksOfTwoThingsBothWaitForTheServer() {
        val store = Memory()
        val session =
            Session(Door("test"), Server("http://127.0.0.1:1", ""), store, CoroutineScope(Dispatchers.Unconfined), "UTC")

        session.write(Commands.finishItem("a", true))
        session.write(Commands.finishItem("b", true))

        assertEquals(2, store.all().size)
        assertEquals(2, session.state.value.writes.size)
    }

    @Test
    fun aRefusedChoiceDoesNotUndoTheOneStillOnItsWay() {
        val sent = Sent<Set<String>>()
        val refused = mutableListOf<String>()
        var asked = 0
        val first = sent.going(setOf("a"), refused::add) { asked++ }
        val second = sent.going(setOf("a", "b"), refused::add) { asked++ }

        first("changed")
        sent.heard()
        // The next touch is built on what shows.
        assertEquals(setOf("a", "b"), sent.value(emptySet()))

        second(null)
        sent.heard()
        assertEquals(setOf("c"), sent.value(setOf("c")))
        assertEquals(listOf("changed"), refused)
        assertEquals(2, asked)
    }

    @Test
    fun theOnlyChoiceRefusedShowsWhatTheServerHas() {
        val sent = Sent<String>()

        sent.going("mine", {}) {}("changed")

        assertEquals("theirs", sent.value("theirs"))
    }
}
