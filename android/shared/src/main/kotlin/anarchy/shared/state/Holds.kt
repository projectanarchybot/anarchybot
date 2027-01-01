// The link is open while somebody needs it: a screen that is seen, a notice being answered, a call.
package anarchy.shared.state

import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.launch

/** `scope` must run one thing at a time, and `first` and `last` are called in it. */
class Holds(
    private val scope: CoroutineScope,
    private val first: () -> Unit,
    private val last: () -> Unit,
) {
    private var holders = 0
    private var busy = 0

    val any: Boolean get() = holders > 0

    /** Whether all that holds it can wait to hear: nobody is looking, nor talking through it. */
    val resting: Boolean get() = busy == 0

    /** What is given back lets go, once. `idle` is what is only kept open. */
    fun hold(idle: Boolean = false): () -> Unit {
        scope.launch {
            if (!idle) busy++
            if (holders++ == 0) first()
        }
        var held = true
        return {
            scope.launch {
                if (held) {
                    held = false
                    if (!idle) busy--
                    if (--holders == 0) last()
                }
            }
        }
    }
}
