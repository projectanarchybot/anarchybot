// The screens of the watch and the way through them: each opens over the one before, and a swipe
// to the side goes back.
package anarchy.watch

import androidx.compose.runtime.mutableStateListOf

sealed interface Page {
    data object Home : Page

    data object Today : Page

    data object More : Page

    /** Speaking: to a bot, or in a conversation already on. */
    data class Talk(
        val agentId: String? = null,
        val conversationId: String? = null,
    ) : Page

    /** What the bot says in a conversation. `finished` is one that ended while the watch was away. */
    data class Answer(
        val conversationId: String,
        val finished: Boolean = false,
    ) : Page

    data class Request(
        val approvalId: String,
    ) : Page

    /** What the watch cannot show or do, said with `why`. */
    data class Phone(
        val why: String,
        val place: String,
    ) : Page

    data class Working(
        val conversationId: String,
        val agentId: String,
    ) : Page

    data class Thing(
        val id: String,
    ) : Page

    data object Tasks : Page

    data object Shopping : Page

    data object Board : Page

    data object Routines : Page

    data object Automations : Page

    data object Mail : Page

    data class Draft(
        val id: String,
    ) : Page

    data object Usage : Page

    data object Pause : Page

    data object Server : Page

    data object Health : Page

    data object Morning : Page

    data object Mission : Page

    /** The bots and groups to call, or to hold a meeting with. */
    data object Calls : Page

    data class Call(
        val conversationId: String,
    ) : Page

    data class Team(
        val conversationId: String,
    ) : Page

    data class Decide(
        val conversationId: String,
        val pointId: String,
    ) : Page

    data object Record : Page

    /** Something said to be kept: a task, a reminder, an expense or a note of a list. */
    data object Note : Page
}

class Pages {
    private val stack = mutableStateListOf<Page>(Page.Home)

    val top: Page get() = stack.last()

    val under: Page? get() = stack.getOrNull(stack.size - 2)

    val depth: Int get() = stack.size

    /** Whether the screen of a call is on the way, on top or under what was opened from it. */
    val calling: Boolean get() = stack.any { it is Page.Call }

    fun open(page: Page) {
        stack.add(page)
    }

    /** In place of the one on top, which there is no going back to. */
    fun replace(page: Page) {
        if (stack.size > 1) stack.removeAt(stack.lastIndex)
        stack.add(page)
    }

    fun back() {
        if (stack.size > 1) stack.removeAt(stack.lastIndex)
    }

    /** From outside, as a notice or a card of the face: over the first screen only. */
    fun go(page: Page) {
        while (stack.size > 1) stack.removeAt(stack.lastIndex)
        if (page != Page.Home) stack.add(page)
    }
}
