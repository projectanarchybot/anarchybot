// What the server tells of calls and meetings, and what the app makes of it.
package anarchy.shared

import anarchy.shared.contract.CallCommands
import anarchy.shared.contract.CallNews
import anarchy.shared.contract.CallRecord
import anarchy.shared.contract.Conversation
import anarchy.shared.contract.Event
import anarchy.shared.contract.Frame
import anarchy.shared.contract.Meeting
import anarchy.shared.contract.MeetingCommands
import anarchy.shared.contract.MeetingEdit
import anarchy.shared.contract.Message
import anarchy.shared.contract.TopicEdit
import anarchy.shared.contract.frameOf
import anarchy.shared.state.Card
import anarchy.shared.state.Row
import anarchy.shared.state.Talk
import anarchy.shared.state.after
import anarchy.shared.state.rows
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Test

class CallsTest {
    private fun news(
        kind: String,
        number: Int = 0,
        text: String = "",
        state: String? = null,
    ) = CallNews(callId = "c", news = kind, state = state, number = number, text = text)

    private fun Talk.then(vararg news: CallNews) = news.fold(this) { now, one -> now.after(one) }

    @Test
    fun theSubtitleFollowsWhatSounds() {
        val talk = Talk().then(news("sentence", 1, "Um."), news("sentence", 2, "Dois.")).copy(playing = 1)

        assertEquals("Um.", talk.current?.text)
        assertEquals("Dois.", talk.next?.text)
    }

    @Test
    fun aBotThatIsCutKeepsOnlyWhatItWasSaying() {
        val talk = Talk().then(news("sentence", 1, "Um."), news("sentence", 2, "Dois.")).copy(playing = 1)

        assertEquals(listOf(1), talk.after(news("hush")).sentences.map { it.number })
        assertEquals("onHold", talk.fallen().state)
        assertEquals(null, talk.fallen().next)
    }

    @Test
    fun speakingToAMutedMicrophoneIsToldOnce() {
        var talk = Talk().mute()
        repeat(5) { talk = talk.took(0.5f) }
        assertFalse(talk.unheard)

        talk = talk.took(0.5f)

        assertTrue(talk.unheard)
        assertFalse(talk.mute().unheard)
    }

    @Test
    fun aQuietPieceStartsTheCountAgain() {
        var talk = Talk().mute()
        repeat(5) { talk = talk.took(0.5f) }
        talk = talk.took(0.01f).took(0.5f)

        assertFalse(talk.unheard)
    }

    @Test
    fun theCallsOfThePersonAndOfAConversationAreRead() {
        val phone = frameOf("""{"type":"phone","phone":{"ringing":{"id":"r","agentId":"a","conversationId":"c"}}}""")
        val calls =
            frameOf("""{"type":"calls","seq":4,"conversationId":"c","calls":[{"id":"k","agentId":"a","startedAt":1,"endedAt":2}]}""")

        assertEquals("r", (phone as Frame.Phoned).phone.ringing?.id)
        val told = (calls as Frame.Change).event as Event.Calls
        assertEquals(listOf("k"), Conversation(id = "c").after(told)?.calls?.map { it.id })
    }

    @Test
    fun whatIsSaidDuringACallIsUnderItsCard() {
        val conversation =
            Conversation(
                id = "c",
                messages = listOf(Message(id = "before", at = 1), Message(id = "during", at = 5), Message(id = "after", at = 9)),
                calls = listOf(CallRecord(id = "k", agentId = "a", startedAt = 4, endedAt = 6)),
            )

        fun read(open: Set<String>) =
            conversation.rows(open).map { row ->
                when (row) {
                    is Row.Said -> row.message.id
                    is Row.Stood -> (row.card as Card.OfCall).call.id
                }
            }

        assertEquals(listOf("before", "k", "after"), read(emptySet()))
        assertEquals(listOf("before", "k", "during", "after"), read(setOf("k")))
    }

    @Test
    fun aMeetingStandsInTheConversationOnlyOnceItEnded() {
        val going = Meeting(id = "m", conversationId = "c", chair = "a", state = "going", startedAt = 1)
        val ended = going.copy(state = "ended", endedAt = 3)

        assertEquals(0, Conversation(id = "c", meetings = listOf(going)).rows(emptySet()).size)
        assertEquals(1, Conversation(id = "c", meetings = listOf(ended)).rows(emptySet()).size)
    }

    @Test
    fun aMeetingIsSavedWithTheKeysTheServerTakes() {
        val edit =
            MeetingEdit(
                bots = listOf("a"),
                topics = listOf(TopicEdit(title = "Contas", minutes = 5)),
                toBoard = false,
                every = "once",
                weekday = 1,
                at = "",
            )

        assertEquals(
            """{"id":"m","edit":{"bots":["a"],"topics":[{"title":"Contas","minutes":5}],""" +
                """"toBoard":false,"every":"once","weekday":1,"at":""},"type":"meetingSave","request":1}""",
            MeetingCommands.save("m", edit).frame(1),
        )
        assertEquals("""{"callId":"k","type":"callHangUp","request":2}""", CallCommands.hangUp("k").frame(2))
    }
}
