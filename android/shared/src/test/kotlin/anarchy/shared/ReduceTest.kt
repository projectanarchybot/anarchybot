package anarchy.shared

import anarchy.shared.contract.Conversation
import anarchy.shared.contract.Event
import anarchy.shared.contract.Frame
import anarchy.shared.contract.Message
import anarchy.shared.contract.Step
import anarchy.shared.contract.frameOf
import anarchy.shared.state.after
import org.junit.Assert.assertEquals
import org.junit.Assert.assertNull
import org.junit.Test

class ReduceTest {
    private val open = Conversation(id = "c", messages = listOf(Message(id = "m", agentId = "b", open = true)))

    private fun Conversation.then(vararg events: Event): Conversation = events.fold(this) { now, event -> requireNotNull(now.after(event)) }

    @Test
    fun anAnswerGrowsAsItComes() {
        val step = Step(id = "s", kind = "read", target = "a.txt")

        val now = open.then(Event.Text("m", "Bom "), Event.Text("m", "dia"), Event.Stepped("m", step), Event.Closed("m"))

        assertEquals("Bom dia", now.messages.single().text)
        assertEquals(false, now.messages.single().open)
        assertEquals(listOf(step), now.messages.single().steps)
    }

    @Test
    fun anAnswerThatSaidNothingLeaves() {
        assertEquals(emptyList<Message>(), open.then(Event.Closed("m")).messages)
    }

    @Test
    fun aMessageThatIsAlreadyThereIsNotRepeated() {
        val said = Event.Said(Message(id = "n", text = "oi"))

        assertEquals(2, open.then(said, said).messages.size)
    }

    @Test
    fun whatTheAppDoesNotKnowIsIgnored() {
        val frame = frameOf("""{"type":"from_the_future","conversationId":"c","seq":3,"more":{}}""")

        assertEquals(Event.Other, (frame as Frame.Change).event)
        assertNull(frameOf("""{"type":"another"}"""))
    }

    @Test
    fun aDeletedConversationIsGone() {
        assertNull(open.after(Event.Removed))
    }
}
