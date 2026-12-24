// The pieces every screen is made of, with the measures the web gives them on a phone (web/src/ui).
package anarchy.app.ui

import anarchy.shared.generated.Art
import anarchy.shared.generated.Icons
import anarchy.shared.generated.LetterSize
import anarchy.shared.generated.LetterSizes
import anarchy.shared.look.Geist
import anarchy.shared.look.Icon
import anarchy.shared.look.LocalColors
import anarchy.shared.look.LocalWords
import anarchy.shared.look.style
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ColumnScope
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.RowScope
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.selection.selectable
import androidx.compose.foundation.selection.selectableGroup
import androidx.compose.foundation.selection.toggleable
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.text.BasicText
import androidx.compose.foundation.text.BasicTextField
import androidx.compose.foundation.text.KeyboardOptions
import androidx.compose.foundation.text.input.InputTransformation
import androidx.compose.foundation.text.input.KeyboardActionHandler
import androidx.compose.foundation.text.input.TextFieldDecorator
import androidx.compose.foundation.text.input.TextFieldLineLimits
import androidx.compose.foundation.text.input.rememberTextFieldState
import androidx.compose.foundation.text.input.setTextAndPlaceCursorAtEnd
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberUpdatedState
import androidx.compose.runtime.snapshotFlow
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.alpha
import androidx.compose.ui.draw.clip
import androidx.compose.ui.draw.shadow
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.SolidColor
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.heading
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.font.FontFamily
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.input.ImeAction
import androidx.compose.ui.text.input.KeyboardType
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp

@Composable
fun Say(
    text: String,
    modifier: Modifier = Modifier,
    size: LetterSize = LetterSizes.s15,
    color: Color = LocalColors.current.ink,
    weight: FontWeight = FontWeight.Normal,
    family: FontFamily = Geist,
    lines: Int = Int.MAX_VALUE,
    align: TextAlign = TextAlign.Start,
) = BasicText(
    text,
    modifier,
    style = size.style(color, weight, family).copy(textAlign = align),
    maxLines = lines,
    overflow = TextOverflow.Ellipsis,
)

/** The title of a screen or of a part of it, which TalkBack jumps between. */
@Composable
fun Title(
    text: String,
    modifier: Modifier = Modifier,
    size: LetterSize = LetterSizes.s28,
) = Say(text, modifier.semantics { heading() }, size, weight = FontWeight.SemiBold)

/** `Light` is the one of the black pill. */
enum class Look { Outline, Strong, Quiet, Light, Danger }

/** As web/src/ui/Button.svelte: a pill, never smaller than the finger. */
@Composable
fun Button(
    text: String,
    onClick: () -> Unit,
    modifier: Modifier = Modifier,
    look: Look = Look.Outline,
    height: Dp = 48.dp,
    enabled: Boolean = true,
) {
    val colors = LocalColors.current
    val ink =
        when (look) {
            Look.Strong -> colors.onStrong
            Look.Quiet -> colors.muted
            Look.Outline -> colors.ink
            Look.Light -> colors.pill
            Look.Danger -> colors.redInk
        }
    Box(
        modifier
            .alpha(if (enabled) 1f else 0.6f)
            .heightIn(min = height)
            .clip(CircleShape)
            .then(
                when (look) {
                    Look.Strong -> Modifier.background(colors.strong)
                    Look.Outline -> Modifier.background(colors.panel).border(1.dp, colors.line, CircleShape)
                    Look.Quiet -> Modifier
                    Look.Light -> Modifier.background(Color.White)
                    Look.Danger -> Modifier.background(colors.redSoft)
                },
            ).clickable(enabled = enabled, role = Role.Button, onClick = onClick)
            .padding(horizontal = 18.dp, vertical = 8.dp),
        Alignment.Center,
    ) { Say(text, color = ink, weight = FontWeight.Medium, align = TextAlign.Center) }
}

/** A button that is only its drawing: the label is what TalkBack says. */
@Composable
fun IconButton(
    art: Art,
    label: String,
    onClick: () -> Unit,
    modifier: Modifier = Modifier,
    size: Dp = 48.dp,
    drawn: Dp = 20.dp,
    fill: Color = Color.Transparent,
    ink: Color = LocalColors.current.ink,
    ring: Color = Color.Transparent,
) {
    Box(
        modifier
            .size(size)
            .clip(CircleShape)
            .background(fill)
            .border(1.5.dp, ring, CircleShape)
            .clickable(role = Role.Button, onClick = onClick)
            .semantics { contentDescription = label },
        Alignment.Center,
    ) { Icon(art, ink, size = drawn) }
}

@Composable
fun Card(
    modifier: Modifier = Modifier,
    radius: Dp = 22.dp,
    edge: Color = LocalColors.current.line,
    padding: Dp = 16.dp,
    content: @Composable ColumnScope.() -> Unit,
) {
    val shape = RoundedCornerShape(radius)
    Column(
        modifier
            .fillMaxWidth()
            .shadow(1.dp, shape)
            .background(LocalColors.current.panel, shape)
            .border(1.dp, edge, shape)
            .padding(padding),
        Arrangement.spacedBy(12.dp),
        content = content,
    )
}

/** The text field of the system, over a text the screen holds. */
@Composable
fun Input(
    value: String,
    onChange: (String) -> Unit,
    modifier: Modifier = Modifier,
    lines: Int = 1,
    keyboard: KeyboardType = KeyboardType.Text,
    onDone: (() -> Unit)? = null,
    filter: InputTransformation? = null,
    decorator: TextFieldDecorator,
) {
    val colors = LocalColors.current
    val field = rememberTextFieldState(value)
    // What the field last said, so that only what the screen sets by itself is written back into it.
    val said = remember { arrayOf(value) }
    val change by rememberUpdatedState(onChange)
    LaunchedEffect(value) {
        if (value != said[0]) {
            said[0] = value
            field.setTextAndPlaceCursorAtEnd(value)
        }
    }
    LaunchedEffect(field) {
        snapshotFlow { field.text.toString() }.collect {
            if (it != said[0]) {
                said[0] = it
                change(it)
            }
        }
    }
    BasicTextField(
        field,
        modifier,
        inputTransformation = filter,
        textStyle = LetterSizes.s16.style(colors.ink),
        keyboardOptions = KeyboardOptions(keyboardType = keyboard, imeAction = if (onDone == null) ImeAction.Default else ImeAction.Done),
        onKeyboardAction = onDone?.let { done -> KeyboardActionHandler { done() } },
        lineLimits = if (lines == 1) TextFieldLineLimits.SingleLine else TextFieldLineLimits.MultiLine(maxHeightInLines = lines),
        cursorBrush = SolidColor(colors.blue),
        decorator = decorator,
    )
}

/** A field of one or more lines in a pill, as the search and the box of the web. */
@Composable
fun Field(
    value: String,
    onChange: (String) -> Unit,
    hint: String,
    modifier: Modifier = Modifier,
    lines: Int = 1,
    keyboard: KeyboardType = KeyboardType.Text,
    onDone: (() -> Unit)? = null,
    leading: Art? = null,
    ring: Color = LocalColors.current.outline,
) {
    val colors = LocalColors.current
    val shape = RoundedCornerShape(24.dp)
    Input(value, onChange, modifier.fillMaxWidth().semantics { contentDescription = hint }, lines, keyboard, onDone) { field ->
        Row(
            Modifier
                .background(colors.panel, shape)
                .border(1.dp, ring, shape)
                .heightIn(min = 48.dp)
                .padding(horizontal = 16.dp, vertical = 10.dp),
            Arrangement.spacedBy(10.dp),
            Alignment.CenterVertically,
        ) {
            if (leading != null) Icon(leading, colors.muted, size = 16.dp)
            Box(Modifier.weight(1f)) {
                if (value.isEmpty()) Say(hint, size = LetterSizes.s16, color = colors.muted)
                field()
            }
        }
    }
}

/** The bar on top of a screen that was opened from another. */
@Composable
fun Header(
    title: String,
    onBack: () -> Unit,
    under: String = "",
    actions: @Composable () -> Unit = {},
) {
    Row(
        Modifier.fillMaxWidth().padding(horizontal = 8.dp, vertical = 6.dp),
        Arrangement.spacedBy(4.dp),
        Alignment.CenterVertically,
    ) {
        IconButton(Icons.chevronLeft, LocalWords.current.back, onBack, size = 44.dp, drawn = 22.dp)
        Column(Modifier.weight(1f)) {
            Say(title, Modifier.semantics { heading() }, LetterSizes.s16, weight = FontWeight.SemiBold, lines = 2)
            if (under.isNotEmpty()) Say(under, size = LetterSizes.s13, color = LocalColors.current.muted, lines = 1)
        }
        actions()
    }
}

/** Orange, with how many wait for the person. */
@Composable
fun Count(
    number: Int,
    modifier: Modifier = Modifier,
) {
    val colors = LocalColors.current
    Box(
        modifier
            .heightIn(min = 20.dp)
            .clip(CircleShape)
            .background(colors.orange)
            .padding(horizontal = 7.dp),
        Alignment.Center,
    ) {
        Say(number.toString(), size = LetterSizes.s12, color = Color.White, weight = FontWeight.SemiBold)
    }
}

/** As web/src/ui/Segmented.svelte: one soft pill, the chosen one raised. */
@Composable
fun Segmented(
    options: List<Pair<String, String>>,
    chosen: String,
    choose: (String) -> Unit,
) {
    val colors = LocalColors.current
    Row(
        Modifier
            .fillMaxWidth()
            .background(colors.field, CircleShape)
            .padding(4.dp)
            .selectableGroup(),
        Arrangement.spacedBy(2.dp),
    ) {
        options.forEach { (value, label) ->
            val on = value == chosen
            Box(
                Modifier
                    .weight(1f)
                    .heightIn(min = 44.dp)
                    .then(if (on) Modifier.shadow(1.dp, CircleShape).background(colors.thumb, CircleShape) else Modifier)
                    .clip(CircleShape)
                    .selectable(on, role = Role.RadioButton) { choose(value) }
                    .padding(horizontal = 8.dp, vertical = 4.dp),
                Alignment.Center,
            ) {
                val ink = if (on) colors.ink else colors.muted
                Say(label, size = LetterSizes.s13, color = ink, weight = FontWeight.Medium, align = TextAlign.Center)
            }
        }
    }
}

/** A line that is on or off, the whole of it to touch. `content` takes the place of the label. */
@Composable
fun Switch(
    label: String,
    on: Boolean,
    enabled: Boolean = true,
    content: (@Composable RowScope.() -> Unit)? = null,
    change: (Boolean) -> Unit,
) {
    val colors = LocalColors.current
    Row(
        Modifier.fillMaxWidth().heightIn(min = 48.dp).toggleable(on, enabled, Role.Switch, onValueChange = change),
        Arrangement.spacedBy(12.dp),
        Alignment.CenterVertically,
    ) {
        if (content == null) Say(label, Modifier.weight(1f)) else content()
        Box(
            Modifier
                .alpha(if (enabled) 1f else 0.6f)
                .size(width = 48.dp, height = 28.dp)
                .background(if (on) colors.strong else colors.line, CircleShape)
                .padding(3.dp),
            if (on) Alignment.CenterEnd else Alignment.CenterStart,
        ) { Box(Modifier.size(22.dp).background(colors.thumb, CircleShape)) }
    }
}
