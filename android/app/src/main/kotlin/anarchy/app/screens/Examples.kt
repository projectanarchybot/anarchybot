// Ready ones to begin from, each with who would do it (web/src/ui/Examples.svelte).
package anarchy.app.screens

import anarchy.app.ui.Button
import anarchy.app.ui.Say
import anarchy.shared.generated.LetterSizes
import anarchy.shared.look.BotFace
import anarchy.shared.look.LocalColors
import anarchy.shared.look.LocalWords
import anarchy.shared.look.named
import anarchy.shared.state.TeamState
import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp

private const val EXAMPLE_SHAPE = "clover"

/** Nothing is made before "Usar", and nobody is chosen for the person. */
@Composable
internal fun Examples(
    state: TeamState,
    examples: List<Pair<String, String>>,
    /** The colour of the face of each, of no bot of the team, where the web draws them so. */
    faces: List<String> = emptyList(),
    /** Lines standing on the page, as the automations have them, instead of one card each. */
    plain: Boolean = false,
    use: (String) -> Unit,
) {
    val colors = LocalColors.current
    val w = LocalWords.current
    val helper = state.bots.firstOrNull() ?: return
    Column(Modifier.fillMaxWidth(), Arrangement.spacedBy(if (plain) 0.dp else 12.dp)) {
        examples.forEachIndexed { at, (name, detail) ->
            val ground = if (plain) Modifier else Modifier.background(colors.field, RoundedCornerShape(22.dp))
            Row(
                Modifier
                    .fillMaxWidth()
                    .then(ground)
                    .heightIn(min = if (plain) 64.dp else 72.dp)
                    .padding(horizontal = if (plain) 8.dp else 14.dp, vertical = 6.dp),
                Arrangement.spacedBy(12.dp),
                Alignment.CenterVertically,
            ) {
                val color = faces.getOrNull(at)
                val shape = if (color == null) helper.shape else EXAMPLE_SHAPE
                BotFace(shape, colors.named(color ?: helper.color), size = if (plain) 36.dp else 40.dp)
                Column(Modifier.weight(1f)) {
                    Say(name, weight = if (plain) FontWeight.Medium else FontWeight.SemiBold)
                    Say(detail, size = LetterSizes.s13, color = colors.muted)
                }
                Button(w.use, { use(name) }, Modifier.semantics { contentDescription = w.useNamed(name) }, height = 44.dp)
            }
        }
    }
}
