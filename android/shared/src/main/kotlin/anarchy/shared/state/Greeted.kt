// The message after which what is usually asked may be offered.
package anarchy.shared.state

import anarchy.shared.contract.Message

/** The longest a greeting is: the server says whether it is one. */
private const val GREETING = 40

/** The last message of a person, when it is short and a bot has answered it. */
fun greetedIn(messages: List<Message>): String? {
    val (said, answer) = messages.takeLast(2).takeIf { it.size == 2 } ?: return null
    val answered = answer.agentId != null && !answer.open
    return said.id.takeIf { answered && said.agentId == null && said.text.length <= GREETING }
}
