// What an event makes of a conversation.
package anarchy.shared.state

import anarchy.shared.contract.Conversation
import anarchy.shared.contract.Event
import anarchy.shared.contract.Message
import anarchy.shared.contract.Step

/** The conversation after the event, or nothing when it was deleted. */
fun Conversation.after(event: Event): Conversation? =
    when (event) {
        is Event.Whole -> event.conversation
        is Event.Team -> copy(agentIds = event.agentIds)
        is Event.Title -> copy(title = event.title)
        Event.Removed -> null
        is Event.Gone -> copy(messages = messages.filterNot { it.id == event.messageId })
        is Event.Said -> said(event.message)
        is Event.Text -> change(event.messageId) { if (it.open) it.copy(text = it.text + event.text) else it }
        is Event.Stepped -> change(event.messageId) { it.copy(steps = put(it.steps, event.step)) }
        is Event.Asks -> change(event.messageId) { it.copy(approval = event.approval) }
        is Event.Closed -> closed(event.messageId)
        is Event.Marked -> change(event.messageId) { it.copy(readBy = event.readBy) }
        is Event.Carded -> change(event.messageId) { it.copy(card = event.card) }
        is Event.Activities -> copy(activities = event.activities)
        is Event.Attachments -> copy(attachments = event.attachments)
        is Event.Calls -> copy(calls = event.calls)
        is Event.Meetings -> copy(meetings = event.meetings)
        is Event.Offered -> copy(serviceOffers = event.offers)
        Event.Other -> this
    }

/** The person's own message is on screen before the server says it, so it is added once. */
fun Conversation.said(message: Message): Conversation =
    if (messages.any { it.id == message.id }) this else copy(messages = messages + message)

private fun Conversation.change(
    messageId: String,
    how: (Message) -> Message,
): Conversation = copy(messages = messages.map { if (it.id == messageId) how(it) else it })

/** An answer that ended before saying or doing anything is nothing to show. */
private fun Conversation.closed(messageId: String): Conversation {
    val message = messages.find { it.id == messageId } ?: return this
    val empty = message.text.isEmpty() && message.steps.isEmpty() && message.approval == null
    return if (empty) copy(messages = messages - message) else change(messageId) { it.copy(open = false) }
}

private fun put(
    steps: List<Step>,
    step: Step,
): List<Step> = if (steps.any { it.id == step.id }) steps.map { if (it.id == step.id) step else it } else steps + step
