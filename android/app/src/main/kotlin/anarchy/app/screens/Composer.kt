// The box one writes in, with what is attached to it from the camera, the photos or the files.
package anarchy.app.screens

import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.text.BasicTextField
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.SolidColor
import androidx.compose.ui.platform.testTag
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.unit.dp
import anarchy.app.ui.IconButton
import anarchy.app.ui.Say
import anarchy.shared.generated.Icons
import anarchy.shared.generated.LetterSizes
import anarchy.shared.look.LocalColors
import anarchy.shared.look.LocalWords
import anarchy.shared.look.style

/** Without `attach`, there is nowhere yet for a file to go and no button for one. */
@Composable
fun AskBox(
    text: String,
    onChange: (String) -> Unit,
    modifier: Modifier = Modifier,
    attach: (() -> Unit)? = null,
    onSend: () -> Unit,
) {
    val colors = LocalColors.current
    val w = LocalWords.current
    val shape = RoundedCornerShape(32.dp)
    Row(
        modifier
            .fillMaxWidth()
            .background(colors.card, shape)
            .border(1.dp, colors.outline, shape)
            .padding(7.dp),
        Arrangement.spacedBy(4.dp),
        Alignment.Bottom,
    ) {
        if (attach != null) IconButton(Icons.plus, w.attach, attach)
        BasicTextField(
            text,
            onChange,
            Modifier.weight(1f).testTag("ask").semantics { contentDescription = w.ask },
            textStyle = LetterSizes.s16.style(colors.ink),
            cursorBrush = SolidColor(colors.blue),
            maxLines = 6,
            decorationBox = { field ->
                Box(Modifier.padding(start = if (attach == null) 12.dp else 4.dp, top = 13.dp, bottom = 13.dp)) {
                    if (text.isEmpty()) Say(w.ask, size = LetterSizes.s16, color = colors.muted, lines = 2)
                    field()
                }
            },
        )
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
