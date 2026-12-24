// The box one writes in, with what is attached to it from the camera, the photos or the files.
package anarchy.app.screens

import anarchy.app.ui.IconButton
import anarchy.app.ui.Input
import anarchy.app.ui.Say
import anarchy.shared.generated.Icons
import anarchy.shared.generated.LetterSizes
import anarchy.shared.look.LocalColors
import anarchy.shared.look.LocalWords
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.shadow
import androidx.compose.ui.focus.onFocusChanged
import androidx.compose.ui.platform.testTag
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.unit.dp

/** `plus` is the button of "+" and what it says. Without it, there is nowhere yet for a file to go. */
@Composable
fun AskBox(
    text: String,
    onChange: (String) -> Unit,
    modifier: Modifier = Modifier,
    plus: Pair<String, () -> Unit>? = null,
    /** The microphone, where there is a voice: it takes the place of the arrow while nothing is written. */
    mic: (@Composable () -> Unit)? = null,
    onSend: () -> Unit,
) {
    val colors = LocalColors.current
    val w = LocalWords.current
    val shape = RoundedCornerShape(32.dp)
    var focused by remember { mutableStateOf(false) }
    Row(
        modifier
            .fillMaxWidth()
            .shadow(3.dp, shape)
            .background(colors.card, shape)
            .border(if (focused) 2.dp else 1.dp, if (focused) colors.blue else colors.outline, shape)
            .onFocusChanged { focused = it.hasFocus }
            .padding(7.dp),
        Arrangement.spacedBy(4.dp),
        Alignment.Bottom,
    ) {
        if (plus != null) IconButton(Icons.plus, plus.first, plus.second)
        Input(text, onChange, Modifier.weight(1f).testTag("ask").semantics { contentDescription = w.ask }, lines = 6) { field ->
            Box(Modifier.padding(start = if (plus == null) 12.dp else 4.dp, top = 13.dp, bottom = 13.dp)) {
                if (text.isEmpty()) Say(w.ask, size = LetterSizes.s16, color = colors.muted, lines = 2)
                field()
            }
        }
        mic?.invoke()
        if (mic == null || text.isNotEmpty()) {
            IconButton(
                Icons.arrowUp,
                w.send,
                { if (text.isNotBlank()) onSend() },
                Modifier.testTag("send"),
                fill = colors.strong,
                ink = colors.onStrong,
            )
        }
    }
}
