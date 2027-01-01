// What a screen sends whole at each change, as the people of a bot or the plan of a meeting.
package anarchy.shared.state

import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue

/**
 * What was chosen shows at once and goes along with the next choice, so that two quick touches lose neither, even
 * when one of them is refused; the server's shows again once it tells something newer.
 */
class Sent<T> {
    private var mine by mutableStateOf<T?>(null)
    private var waiting = 0

    fun value(told: T?): T? = mine ?: told

    /**
     * `next` is about to be sent. Call what is given back with why the server refused it, or nothing when it took it.
     * `settled` asks the server again for what it has.
     */
    fun going(
        next: T,
        refused: (String) -> Unit,
        settled: () -> Unit,
    ): (String?) -> Unit {
        mine = next
        waiting += 1
        return { why ->
            waiting -= 1
            if (why != null) {
                // One still on its way carries the whole choice.
                if (waiting == 0) mine = null
                refused(why)
            }
            if (why != null || waiting == 0) settled()
        }
    }

    fun heard() {
        if (waiting == 0) mine = null
    }
}
