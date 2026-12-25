// What a form of routine or automation is writing: kept when the screen turns, and the secret of an
// address called from outside, which the server tells once.
package anarchy.app.screens

import anarchy.app.MainActivity
import anarchy.app.graph
import anarchy.shared.contract.Command
import anarchy.shared.contract.PageCommands
import anarchy.shared.contract.Wire
import anarchy.shared.generated.Words
import anarchy.shared.look.LocalWords
import anarchy.shared.state.TeamState
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.MutableState
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import kotlinx.serialization.KSerializer
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.jsonObject

class Draft<T>(
    private val serializer: KSerializer<T>,
    held: MutableState<String>,
    sent: MutableState<String>,
    private val words: Words,
) {
    private var kept by held
    private var saved by sent

    /** Why the server did not take what was asked of it. */
    var failure by mutableStateOf<String?>(null)

    /** Told once: kept only while the form is open. */
    var address by mutableStateOf<JsonObject?>(null)
        private set

    val value: T get() = Wire.decodeFromString(serializer, kept)
    val before: T get() = Wire.decodeFromString(serializer, saved)
    val dirty: Boolean get() = kept != saved

    fun change(how: T) {
        kept = Wire.encodeToString(serializer, how)
    }

    /** What is about to be sent is what the server will have. */
    fun keep(sent: T) {
        change(sent)
        saved = kept
        failure = null
    }

    fun failed(
        reason: String,
        error: String?,
    ) {
        failure = words.refusal[reason] ?: error
    }

    fun makeAddress(
        activity: MainActivity,
        id: String,
    ) = activity.graph.tell {
        ask(PageCommands.newCallAddress(id)) { reply ->
            address = reply.body["callAddress"]?.jsonObject
            failed(reply.reason, reply.error)
        }
    }

    /** What the form says went wrong, here or with what was written before. */
    fun told(state: TeamState): String? = failure ?: state.denied?.let { words.refusal[it] ?: it }
}

@Composable
fun <T> rememberDraft(
    serializer: KSerializer<T>,
    opened: T,
): Draft<T> {
    val words = LocalWords.current
    val kept = rememberSaveable { mutableStateOf(Wire.encodeToString(serializer, opened)) }
    val saved = rememberSaveable { mutableStateOf(kept.value) }
    return remember(words) { Draft(serializer, kept, saved, words) }
}

/**
 * A whole value sent at each change. What was chosen shows at once and goes along with the next
 * choice, so that two quick touches lose neither; the server's shows again once it tells something newer.
 */
class Sent<T> {
    private var mine by mutableStateOf<T?>(null)
    private var waiting = 0

    fun value(told: T?): T? = mine ?: told

    /** `settled` asks the server again for what it has, once nothing is on its way or it refused. */
    fun send(
        activity: MainActivity,
        next: T,
        command: Command,
        refused: (String) -> Unit,
        settled: () -> Unit,
    ) {
        mine = next
        waiting += 1
        activity.change(command, {
            waiting -= 1
            mine = null
            refused(it)
            settled()
        }) {
            waiting -= 1
            if (waiting == 0) settled()
        }
    }

    fun heard() {
        if (waiting == 0) mine = null
    }
}

@Composable
fun <T> rememberSent(told: T?): Sent<T> {
    val sent = remember { Sent<T>() }
    LaunchedEffect(told) { sent.heard() }
    return sent
}
