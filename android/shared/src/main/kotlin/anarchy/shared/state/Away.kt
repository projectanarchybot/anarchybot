// The server is said to be away only when it stays so, never at each loss of signal.
package anarchy.shared.state

import kotlinx.coroutines.delay
import kotlinx.coroutines.flow.Flow
import kotlinx.coroutines.flow.collectLatest
import kotlinx.coroutines.flow.distinctUntilChanged

const val AWAY_AFTER_MS = 10 * 60 * 1000L

/** Calls `away` once for each stretch of `after` milliseconds in which `answering` stays false. */
suspend fun Flow<Boolean>.whenAway(
    after: Long,
    away: () -> Unit,
) = distinctUntilChanged().collectLatest { answering ->
    if (!answering) {
        delay(after)
        away()
    }
}
