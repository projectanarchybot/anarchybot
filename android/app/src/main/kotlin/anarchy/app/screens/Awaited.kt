// A part of the settings that only the server can tell: asked when it shows, and said when it could
// not be, as with no connection or with a server older than the part.
package anarchy.app.screens

import anarchy.app.MainActivity
import anarchy.app.ui.Button
import anarchy.app.ui.Say
import anarchy.shared.contract.Command
import anarchy.shared.look.LocalColors
import anarchy.shared.look.LocalWords
import anarchy.shared.look.pageWords
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import kotlinx.serialization.KSerializer

/** What came, and whether it came at all: a part may well be nothing, as with no quiet hours. */
internal class Awaited<T>(
    val answer: Answer<T>,
) {
    var came by mutableStateOf(false)
    val value get() = answer.value
}

/** Asks `command` once the part shows and says how it goes until the answer is there. */
@Composable
internal fun <T> told(
    activity: MainActivity,
    command: Command,
    field: String,
    serializer: KSerializer<T>,
): Awaited<T> {
    val w = LocalWords.current
    val held = remember(field) { Awaited(Answer<T>()) }
    var tries by remember { mutableStateOf(0) }
    LaunchedEffect(field, tries) {
        held.answer.failure = ""
        held.answer.ask(activity, w, command, field, serializer) { held.came = true }
    }
    if (!held.came) {
        if (held.answer.failure.isEmpty()) {
            Loading()
        } else {
            Say(w.app_partUnavailable, color = LocalColors.current.muted)
            Button(pageWords().profileYear_again, { tries++ }, Modifier.fillMaxWidth())
        }
    }
    return held
}
