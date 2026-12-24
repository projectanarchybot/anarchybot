// Someone changed what is being written: the difference from theirs to mine, and which stays
// (web/src/ui/Meanwhile.svelte).
package anarchy.app.screens

import anarchy.app.ui.Button
import anarchy.app.ui.Look
import anarchy.app.ui.Say
import anarchy.shared.generated.LetterSizes
import anarchy.shared.look.LocalColors
import anarchy.shared.look.pageWords
import anarchy.shared.look.soft
import anarchy.shared.things.difference
import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.FlowRow
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.runtime.Composable
import androidx.compose.runtime.remember
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.font.FontFamily
import androidx.compose.ui.unit.dp

@Composable
internal fun Meanwhile(
    note: String,
    label: String,
    theirs: String,
    mine: String,
    keep: () -> Unit,
    take: () -> Unit,
) {
    val pages = pageWords()
    val colors = LocalColors.current
    val lines = remember(theirs, mine) { difference(theirs, mine) }
    Column(verticalArrangement = Arrangement.spacedBy(12.dp)) {
        Say(
            note,
            Modifier.fillMaxWidth().background(colors.soft("orange"), RoundedCornerShape(14.dp)).padding(16.dp, 12.dp),
            color = colors.orangeInk,
        )
        Column(
            Modifier
                .fillMaxWidth()
                .clip(RoundedCornerShape(16.dp))
                .background(colors.field)
                .padding(vertical = 8.dp)
                .semantics { contentDescription = label },
        ) {
            lines.forEach { line ->
                val (sign, ground) =
                    when (line.kind) {
                        "removed" -> "- " to colors.redSoft
                        "added" -> "+ " to colors.soft("green")
                        else -> "  " to Color.Transparent
                    }
                Say(
                    sign + line.text,
                    Modifier.fillMaxWidth().background(ground).padding(horizontal = 12.dp),
                    size = LetterSizes.s13,
                    family = FontFamily.Monospace,
                )
            }
        }
        FlowRow(horizontalArrangement = Arrangement.spacedBy(8.dp), verticalArrangement = Arrangement.spacedBy(8.dp)) {
            Button(pages.meanwhile_keepMine, keep, look = Look.Strong)
            Button(pages.meanwhile_takeTheirs, take)
        }
    }
}
