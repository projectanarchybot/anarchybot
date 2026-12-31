// One line of a thing, whatever its kind, as web/src/things/Row.svelte.
package anarchy.app.screens

import anarchy.app.ui.Say
import anarchy.app.ui.Segments
import anarchy.app.ui.Tag
import anarchy.shared.generated.Art
import anarchy.shared.generated.Icons
import anarchy.shared.generated.LetterSizes
import anarchy.shared.look.Icon
import anarchy.shared.look.LocalColors
import anarchy.shared.look.inkOf
import anarchy.shared.look.named
import anarchy.shared.look.pageWords
import anarchy.shared.look.soft
import anarchy.shared.things.Lead
import anarchy.shared.things.RowView
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.selection.toggleable
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import kotlin.math.min

/** The most bars a habit is drawn with. */
private const val MOST_BARS = 14

/** The drawing of a kind, coloured by its tone, as web/src/ui/IconTile.svelte. */
@Composable
fun Tile(
    art: Art,
    tone: String,
    size: Dp = 36.dp,
) {
    val colors = LocalColors.current
    Icon(art, if (tone == "field") colors.muted else colors.named(tone), size = size, lit = true)
}

/** A box to mark, round and green once marked. */
@Composable
fun Mark(
    done: Boolean,
    label: String,
    mark: ((Boolean) -> Unit)?,
) {
    val colors = LocalColors.current
    Box(
        Modifier
            .size(48.dp)
            .toggleable(done, enabled = mark != null, role = Role.Checkbox) { mark?.invoke(it) }
            .semantics { contentDescription = label },
        Alignment.Center,
    ) {
        Box(
            Modifier
                .size(28.dp)
                .clip(CircleShape)
                .background(if (done) colors.green else Color.Transparent)
                .border(1.5.dp, if (done) colors.green else colors.outline, CircleShape),
            Alignment.Center,
        ) { if (done) Icon(Icons.check, Color.White, size = 15.dp) }
    }
}

/** `open` is a touch on the words; `end` comes after the word that ends the line. */
@Composable
fun ThingRow(
    view: RowView,
    open: (() -> Unit)? = null,
    mark: ((Boolean) -> Unit)? = null,
    end: @Composable () -> Unit = {},
) {
    val colors = LocalColors.current
    val pages = pageWords()
    val lead = view.lead
    val check = lead as? Lead.Check
    val shape = RoundedCornerShape(if (check != null) 16.dp else 22.dp)
    Row(
        Modifier
            .fillMaxWidth()
            .heightIn(min = 64.dp)
            .clip(shape)
            .background(colors.panel)
            .border(1.dp, colors.line, shape)
            .padding(horizontal = 12.dp, vertical = 6.dp),
        Arrangement.spacedBy(10.dp),
        Alignment.CenterVertically,
    ) {
        when (lead) {
            is Lead.Check -> Mark(lead.done, pages.things_mark(view.title), mark)
            is Lead.Letter ->
                Box(Modifier.size(36.dp).background(colors.soft(lead.tone), CircleShape), Alignment.Center) {
                    Say(lead.letter, color = colors.inkOf(lead.tone), weight = FontWeight.SemiBold)
                }
            is Lead.Drawn -> Tile(lead.icon, lead.tone)
            null -> Unit
        }
        Column(
            Modifier
                .weight(1f)
                .heightIn(min = 48.dp)
                .then(if (open == null) Modifier else Modifier.clickable(role = Role.Button, onClick = open)),
            Arrangement.spacedBy(2.dp, Alignment.CenterVertically),
        ) {
            Say(
                view.title,
                size = LetterSizes.s16,
                color = if (check?.done == true) colors.muted else colors.ink,
                weight = if (check != null) FontWeight.Normal else FontWeight.SemiBold,
                lines = 2,
            )
            val under = listOf(view.end.takeIf { check != null }.orEmpty(), view.sub).filter { it.isNotEmpty() }
            if (under.isNotEmpty()) Say(under.joinToString(", "), size = LetterSizes.s13, color = colors.muted, lines = 2)
            view.week?.let { (done, of) ->
                Say(pages.things_ofWeek(done, of), size = LetterSizes.s13, color = colors.muted)
                Segments(List(min(of, MOST_BARS)) { it < done }, colors.green)
            }
        }
        if (view.end.isNotEmpty() && check == null) Say(view.end, weight = FontWeight.Medium, lines = 1)
        view.tag?.let { Tag(it.first, it.second) }
        end()
    }
}
