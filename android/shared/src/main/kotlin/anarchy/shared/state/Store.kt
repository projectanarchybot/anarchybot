// What is kept on the device, so that what was seen opens at once and without the internet.
package anarchy.shared.state

import anarchy.shared.contract.Conversation
import anarchy.shared.contract.Home
import anarchy.shared.contract.Workspace
import anarchy.shared.link.Outbox

class Kept(
    val workspace: Workspace?,
    val home: Home?,
    val conversations: List<Conversation>,
)

interface Store : Outbox {
    fun load(): Kept

    fun keep(workspace: Workspace)

    fun keep(home: Home)

    fun keep(conversation: Conversation)

    /** Whatever conversation is not among these is taken off the device. */
    fun keepOnly(conversationIds: Set<String>)

    fun erase()
}
