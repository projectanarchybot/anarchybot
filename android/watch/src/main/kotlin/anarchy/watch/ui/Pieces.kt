// The pieces of the drawings of the watch: its words, pills, round buttons and rows.
package anarchy.watch.ui

import anarchy.shared.generated.Art
import anarchy.shared.generated.LetterSize
import anarchy.shared.look.Icon
import anarchy.shared.look.style
import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.RowScope
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.text.BasicText
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.heading
import androidx.compose.ui.semantics.SemanticsPropertyReceiver
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp

/** Words centred, in the letters of the web, `size` units high on a `line` of its own. */
@Composable
fun Say(
    text: String,
    size: Float = 15f,
    line: Float = 20f,
    color: Color = Colors.ink,
    weight: FontWeight = FontWeight.Normal,
    lines: Int = Int.MAX_VALUE,
    /** What TalkBack is told of them besides the words. */
    told: SemanticsPropertyReceiver.() -> Unit = {},
) {
    val style = LetterSize(size, line).style(color, weight).copy(textAlign = TextAlign.Center)
    BasicText(text, Modifier.semantics(properties = told), style, maxLines = lines, overflow = TextOverflow.Ellipsis)
}

@Composable
fun Strong(
    text: String,
    size: Float = 18f,
    line: Float = 24f,
    color: Color = Colors.ink,
) = Say(text, size, line, color, FontWeight.SemiBold) { heading() }

@Composable
fun Small(
    text: String,
    color: Color = Colors.muted,
    size: Float = 13f,
) = Say(text, size, size + 5f, color)

/** The head of a list: the icon of what it is and its name. */
@Composable
fun Head(
    text: String,
    icon: Art? = null,
    tone: Color = Colors.ink,
) {
    Row(horizontalArrangement = Arrangement.spacedBy(7.dp), verticalAlignment = Alignment.CenterVertically) {
        icon?.let { Icon(it, tone, size = 24.dp, lit = true) }
        Strong(text, 15f, 20f)
    }
}

/** What is done by a touch. The one that carries the screen on is strong. */
@Composable
fun Pill(
    label: String,
    strong: Boolean = false,
    width: Dp = 102.dp,
    icon: Art? = null,
    enabled: Boolean = true,
    onClick: () -> Unit,
) {
    val ink = if (strong) Color.White else Colors.ink
    Row(
        Modifier
            .widthIn(min = width)
            .heightIn(min = 48.dp)
            .clip(RoundedCornerShape(24.dp))
            .background(if (strong) Colors.blue else Colors.field)
            .clickable(enabled = enabled, role = Role.Button, onClick = onClick)
            .padding(horizontal = 12.dp),
        horizontalArrangement = Arrangement.spacedBy(7.dp, Alignment.CenterHorizontally),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        icon?.let { Icon(it, ink, size = 17.dp, lit = strong) }
        Say(label, color = ink, weight = FontWeight.SemiBold)
    }
}

@Composable
fun Both(content: @Composable RowScope.() -> Unit) =
    Row(horizontalArrangement = Arrangement.spacedBy(8.dp), verticalAlignment = Alignment.CenterVertically, content = content)

/** A round button with only an icon, which `label` says to who cannot see it. */
@Composable
fun Ball(
    icon: Art,
    label: String,
    color: Color = Colors.field,
    size: Dp = 52.dp,
    onClick: () -> Unit,
) {
    Box(
        Modifier
            .size(size)
            .clip(CircleShape)
            .background(color)
            .clickable(role = Role.Button, onClick = onClick)
            .semantics { contentDescription = label },
        contentAlignment = Alignment.Center,
    ) {
        Icon(icon, Color.White, size = size * 0.42f, lit = true)
    }
}

/** A row of a list: what it is of, its name, what is said of it and what it can do. */
@Composable
fun Line(
    title: String,
    sub: String? = null,
    onClick: (() -> Unit)? = null,
    label: String? = null,
    leading: (@Composable () -> Unit)? = null,
    trailing: (@Composable () -> Unit)? = null,
) {
    Row(
        Modifier
            .width(236.dp)
            .heightIn(min = 56.dp)
            .clip(RoundedCornerShape(28.dp))
            .background(Colors.field)
            .then(if (onClick == null) Modifier else Modifier.clickable(role = Role.Button, onClickLabel = label, onClick = onClick))
            .semantics(mergeDescendants = true) {}
            .padding(horizontal = 12.dp, vertical = 6.dp),
        horizontalArrangement = Arrangement.spacedBy(10.dp),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        leading?.invoke()
        Column(Modifier.weight(1f)) {
            Across(title, 15f, 19f, Colors.ink, FontWeight.SemiBold)
            sub?.let { Across(it, 12f, 16f, Colors.muted, FontWeight.Normal) }
        }
        trailing?.invoke()
    }
}

/** One line of the words of a row, from its start. */
@Composable
private fun Across(
    text: String,
    size: Float,
    line: Float,
    color: Color,
    weight: FontWeight,
) = BasicText(text, style = LetterSize(size, line).style(color, weight), maxLines = 2, overflow = TextOverflow.Ellipsis)
