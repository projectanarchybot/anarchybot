// A conversation with its cards: each call, and each meeting that ended, stands where it began, and
// what was said in it is under the card only when it is open. As web/src/lib/thread.ts.
package anarchy.shared.state

import anarchy.shared.contract.CallRecord
import anarchy.shared.contract.Conversation
import anarchy.shared.contract.Meeting
import anarchy.shared.contract.Message

sealed interface Card {
    val id: String
    val startedAt: Long
    val endedAt: Long

    class OfCall(
        val call: CallRecord,
    ) : Card {
        override val id get() = call.id
        override val startedAt get() = call.startedAt
        override val endedAt get() = call.endedAt
    }

    class OfMeeting(
        val meeting: Meeting,
        override val startedAt: Long,
        override val endedAt: Long,
    ) : Card {
        override val id get() = meeting.id
    }
}

sealed interface Row {
    class Said(
        val message: Message,
    ) : Row

    class Stood(
        val card: Card,
    ) : Row
}

/** The calls, and the meetings that ended, the oldest first. */
fun Conversation.cards(): List<Card> {
    val held =
        meetings.mapNotNull { meeting ->
            val began = meeting.startedAt
            val ended = meeting.endedAt
            if (meeting.state == "ended" && began != null && ended != null) Card.OfMeeting(meeting, began, ended) else null
        }
    return (calls.map(Card::OfCall) + held).sortedBy { it.startedAt }
}

/** The messages and the cards in the order they are read, with those of the closed cards left out. */
fun Conversation.rows(open: Set<String>): List<Row> {
    val cards = cards()
    if (cards.isEmpty()) return messages.map(Row::Said)
    val oldest = messages.firstOrNull()?.at ?: 0
    // One that began and ended before what was loaded comes with it.
    val waiting = if (hasOlder) cards.filter { it.endedAt >= oldest } else cards
    val rows = mutableListOf<Row>()
    var next = 0
    for (message in messages) {
        while (next < waiting.size && waiting[next].startedAt <= message.at) rows += Row.Stood(waiting[next++])
        val folded = waiting.take(next).any { message.at <= it.endedAt && it.id !in open }
        if (!folded) rows += Row.Said(message)
    }
    return rows + waiting.drop(next).map(Row::Stood)
}
