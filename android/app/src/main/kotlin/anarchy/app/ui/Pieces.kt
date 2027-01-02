// The pieces every screen is made of, with the measures the web gives them on a phone (web/src/ui).
package anarchy.app.ui

import anarchy.shared.generated.Art
import anarchy.shared.generated.Icons
import anarchy.shared.generated.LetterSize
import anarchy.shared.generated.LetterSizes
import anarchy.shared.look.Geist
import anarchy.shared.look.GeistMono
import anarchy.shared.look.Icon
import anarchy.shared.look.LocalColors
import anarchy.shared.look.LocalWords
import anarchy.shared.look.inkOf
import anarchy.shared.look.soft
import anarchy.shared.look.style
import androidx.compose.foundation.Canvas
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.horizontalScroll
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ColumnScope
import androidx.compose.foundation.layout.FlowRow
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.RowScope
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.selection.selectable
import androidx.compose.foundation.selection.selectableGroup
import androidx.compose.foundation.selection.toggleable
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.text.BasicSecureTextField
import androidx.compose.foundation.text.BasicText
import androidx.compose.foundation.text.BasicTextField
import androidx.compose.foundation.text.KeyboardOptions
import androidx.compose.foundation.text.TextAutoSize
import androidx.compose.foundation.text.input.InputTransformation
import androidx.compose.foundation.text.input.KeyboardActionHandler
import androidx.compose.foundation.text.input.TextFieldDecorator
import androidx.compose.foundation.text.input.TextFieldLineLimits
import androidx.compose.foundation.text.input.TextFieldState
import androidx.compose.foundation.text.input.rememberTextFieldState
import androidx.compose.foundation.text.input.setTextAndPlaceCursorAtEnd
import androidx.compose.foundation.verticalScroll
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
import androidx.compose.ui.geometry.CornerRadius
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.SolidColor
import androidx.compose.ui.platform.LocalDensity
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
import androidx.compose.ui.unit.sp
import kotlin.math.roundToInt

private val LEAST_FITTED = 10.dp
private val LEAST_TITLE = 140.dp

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
    /** Where the room cannot grow, as in a bar of tabs: large letters shrink to fit instead of being cut. */
    fitted: Boolean = false,
) = BasicText(
    text,
    modifier,
    style = size.style(color, weight, family).copy(textAlign = align),
    maxLines = lines,
    // A text cut with dots is taken by the sizing as one that fits, and it would stop too early.
    overflow = if (fitted) TextOverflow.Clip else TextOverflow.Ellipsis,
    // A word broken into lines is taken by the sizing as one that fits.
    softWrap = !fitted,
    // The least is a length on the screen: in letters it would grow with them, and nothing would fit.
    autoSize =
        if (fitted) {
            val least = with(LocalDensity.current) { LEAST_FITTED.toSp() }
            TextAutoSize.StepBased(minFontSize = least, maxFontSize = size.font.sp)
        } else {
            null
        },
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
    /** Drawn before the word. */
    icon: Art? = null,
) {
    val colors = LocalColors.current
    val ink =
        when (look) {
            Look.Strong -> colors.onStrong
            Look.Danger -> colors.redInk
            Look.Quiet -> colors.muted
            Look.Outline -> colors.ink
            Look.Light -> colors.pill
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
                    Look.Danger -> Modifier.background(colors.redSoft)
                    Look.Quiet -> Modifier
                    Look.Light -> Modifier.background(Color.White)
                },
            ).clickable(enabled = enabled, role = Role.Button, onClick = onClick)
            .padding(horizontal = 18.dp, vertical = 8.dp),
        Alignment.Center,
    ) {
        Row(horizontalArrangement = Arrangement.spacedBy(8.dp), verticalAlignment = Alignment.CenterVertically) {
            if (icon != null) Icon(icon, ink, size = 16.dp)
            Say(text, color = ink, weight = FontWeight.Medium, align = TextAlign.Center)
        }
    }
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
    enabled: Boolean = true,
) {
    Box(
        modifier
            .size(size)
            .alpha(if (enabled) 1f else 0.4f)
            .clip(CircleShape)
            .background(fill)
            .border(1.5.dp, ring, CircleShape)
            .clickable(enabled = enabled, role = Role.Button, onClick = onClick)
            .semantics { contentDescription = label },
        Alignment.Center,
    ) { Icon(art, ink, size = drawn) }
}

/** A name and what is said under it, with a drawing before and a button after. */
@Composable
fun Entry(
    title: String,
    detail: String,
    open: (() -> Unit)? = null,
    wrong: Boolean = false,
    weight: FontWeight = FontWeight.Medium,
    modifier: Modifier = Modifier,
    lead: @Composable () -> Unit = {},
    end: @Composable () -> Unit = {},
) {
    val colors = LocalColors.current
    Row(modifier.fillMaxWidth().heightIn(min = 48.dp), Arrangement.spacedBy(12.dp), Alignment.CenterVertically) {
        lead()
        Column(Modifier.weight(1f).then(if (open == null) Modifier else Modifier.clickable(onClick = open))) {
            Say(title, weight = weight, lines = 2)
            Say(detail, size = LetterSizes.s13, color = if (wrong) colors.redInk else colors.muted)
        }
        end()
    }
}

/** A line between the parts of a card. */
@Composable
fun Divider() = Box(Modifier.fillMaxWidth().height(1.dp).background(LocalColors.current.line))

/** What is run in a terminal, or what a bot asks to run: whole however long. */
@Composable
fun CommandText(text: String) {
    Box(
        Modifier
            .fillMaxWidth()
            .heightIn(max = 200.dp)
            .background(LocalColors.current.field, RoundedCornerShape(14.dp))
            .verticalScroll(rememberScrollState())
            .horizontalScroll(rememberScrollState())
            .padding(horizontal = 16.dp, vertical = 12.dp),
    ) { Say(text, size = LetterSizes.s13, family = GeistMono) }
}

@Composable
fun Card(
    modifier: Modifier = Modifier,
    radius: Dp = 22.dp,
    edge: Color = LocalColors.current.line,
    padding: Dp = 16.dp,
    spacing: Dp = 12.dp,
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
        Arrangement.spacedBy(spacing),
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
    /** What is written is not shown, as a password. */
    hidden: Boolean = false,
    /** Never written down with the screen: a password, a code, a key. */
    secret: Boolean = hidden,
    decorator: TextFieldDecorator,
) {
    val colors = LocalColors.current
    val field = if (secret) remember { TextFieldState(value) } else rememberTextFieldState(value)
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
    val style = LetterSizes.s16.style(colors.ink)
    val options = KeyboardOptions(keyboardType = keyboard, imeAction = if (onDone == null) ImeAction.Default else ImeAction.Done)
    val action = onDone?.let { done -> KeyboardActionHandler { done() } }
    if (hidden) {
        BasicSecureTextField(
            field,
            modifier,
            inputTransformation = filter,
            textStyle = style,
            keyboardOptions = options,
            onKeyboardAction = action,
            cursorBrush = SolidColor(colors.blue),
            decorator = decorator,
        )
    } else {
        BasicTextField(
            field,
            modifier,
            inputTransformation = filter,
            textStyle = style,
            keyboardOptions = options,
            onKeyboardAction = action,
            lineLimits = if (lines == 1) TextFieldLineLimits.SingleLine else TextFieldLineLimits.MultiLine(maxHeightInLines = lines),
            cursorBrush = SolidColor(colors.blue),
            decorator = decorator,
        )
    }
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
    hidden: Boolean = false,
    /** A field of a form, as `control` of the web: round corners, and room for more than one line. */
    boxed: Boolean = false,
    /** What TalkBack calls it, when the hint is not its name. */
    label: String = hint,
    secret: Boolean = hidden,
) {
    val colors = LocalColors.current
    val shape = RoundedCornerShape(if (boxed) 14.dp else 24.dp)
    val named = modifier.fillMaxWidth().semantics { contentDescription = label }
    Input(value, onChange, named, lines, keyboard, onDone, hidden = hidden, secret = secret) { field ->
        Row(
            Modifier
                .background(if (boxed) colors.field else colors.panel, shape)
                .border(1.dp, ring, shape)
                .heightIn(min = if (boxed && lines > 1) 88.dp else 48.dp)
                .padding(horizontal = 16.dp, vertical = if (boxed) 12.dp else 10.dp),
            Arrangement.spacedBy(10.dp),
            if (boxed && lines > 1) Alignment.Top else Alignment.CenterVertically,
        ) {
            if (leading != null) Icon(leading, colors.muted, size = 16.dp)
            Box(Modifier.weight(1f)) {
                if (value.isEmpty()) Say(hint, size = LetterSizes.s16, color = colors.muted)
                field()
            }
        }
    }
}

/** The bar on top of a screen that was opened from another. `section`: one with the tabs under it. */
@Composable
fun Header(
    title: String,
    onBack: () -> Unit,
    under: String = "",
    section: Boolean = false,
    /** What a touch on the title opens. */
    open: (() -> Unit)? = null,
    actions: @Composable () -> Unit = {},
) {
    // A row that breaks: with large letters what is done with the page goes under its title, never off it.
    FlowRow(
        Modifier.fillMaxWidth().padding(horizontal = 8.dp, vertical = 6.dp),
        Arrangement.spacedBy(4.dp, Alignment.End),
        itemVerticalAlignment = Alignment.CenterVertically,
    ) {
        IconButton(Icons.chevronLeft, LocalWords.current.back, onBack, size = 44.dp, drawn = 22.dp)
        val opens = if (open == null) Modifier else Modifier.clickable(role = Role.Button, onClick = open)
        Column(Modifier.weight(1f).widthIn(min = LEAST_TITLE).then(opens)) {
            val size = if (section) LetterSizes.s22 else LetterSizes.s16
            Say(title, Modifier.semantics { heading() }, size, weight = FontWeight.SemiBold, lines = 2)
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
    ink: Color = Color.White,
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
        Say(number.toString(), size = LetterSizes.s12, color = ink, weight = FontWeight.SemiBold)
    }
}

/** A line that is on or off, the whole of it to touch. `note` says what it means, under it; `content` takes the place of both. */
@Composable
fun Switch(
    label: String,
    on: Boolean,
    note: String = "",
    lead: @Composable () -> Unit = {},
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
        lead()
        if (content == null) {
            Column(Modifier.weight(1f)) {
                Say(label)
                if (note.isNotEmpty()) Say(note, size = LetterSizes.s13, color = colors.muted)
            }
        } else {
            content()
        }
        Knob(on, enabled)
    }
}

/** The switch alone, where what it turns is drawn beside it: `label` is only said. */
@Composable
fun Toggle(
    label: String,
    on: Boolean,
    enabled: Boolean,
    change: (Boolean) -> Unit,
) = Box(
    Modifier
        .size(48.dp)
        .toggleable(on, enabled = enabled, role = Role.Switch, onValueChange = change)
        .semantics { contentDescription = label },
    Alignment.Center,
) { Knob(on, enabled = true) }

/** As web/src/ui/Switch.svelte, in both themes. */
@Composable
private fun Knob(
    on: Boolean,
    enabled: Boolean,
) {
    val colors = LocalColors.current
    Box(
        Modifier
            .alpha(if (enabled) 1f else 0.6f)
            .size(width = 44.dp, height = 26.dp)
            .background(if (on) colors.blue else colors.outline, CircleShape)
            .padding(3.dp),
        if (on) Alignment.CenterEnd else Alignment.CenterStart,
    ) { Box(Modifier.size(20.dp).background(Color.White, CircleShape)) }
}

/** A measure drawn as short bars, as web/src/ui/Meter.svelte. It says nothing: the numbers beside it do. */
@Composable
fun Meter(
    value: Float,
    bars: Int,
    color: Color = LocalColors.current.blue,
    height: Dp = 22.dp,
) {
    val rest = LocalColors.current.line
    Canvas(Modifier.fillMaxWidth().height(height)) {
        val gap = 2.dp.toPx()
        val width = (size.width - gap * (bars - 1)) / bars
        val lit = (value.coerceIn(0f, 1f) * bars).roundToInt()
        repeat(bars) { at ->
            val ink = if (at < lit) color else rest
            drawRoundRect(ink, Offset(at * (width + gap), 0f), Size(width, size.height), CornerRadius(2.dp.toPx()))
        }
    }
}

/** A short word on a soft ground, as web/src/ui/Tag.svelte. */
@Composable
fun Tag(
    text: String,
    tone: String = "field",
    /** Drawn before the word, and the pill is taller for it. */
    icon: Art? = null,
    /** A small round mark of the tone before the word, for how something stands. */
    dot: Boolean = false,
) {
    val colors = LocalColors.current
    Row(
        Modifier
            .heightIn(min = if (icon == null) 26.dp else 30.dp)
            .background(colors.soft(tone), CircleShape)
            .padding(horizontal = 10.dp),
        Arrangement.spacedBy(6.dp),
        Alignment.CenterVertically,
    ) {
        if (icon != null) Icon(icon, colors.inkOf(tone), size = 14.dp)
        if (dot) Box(Modifier.size(6.dp).background(colors.inkOf(tone), CircleShape))
        Say(text, size = LetterSizes.s12, color = colors.inkOf(tone), weight = FontWeight.Medium, lines = 1)
    }
}

/** A few choices drawn as one control, as web/src/ui/Segmented.svelte: they share the width, in rows of `columns`. */
@Composable
fun <T> Segmented(
    label: String,
    options: List<Pair<T, String>>,
    chosen: T,
    choose: (T) -> Unit,
    modifier: Modifier = Modifier,
    columns: Int = options.size,
    /** Drawn before each name, as the mark of whose it is. */
    lead: @Composable (T) -> Unit = {},
) {
    val colors = LocalColors.current
    Column(
        modifier
            .fillMaxWidth()
            .background(colors.field, RoundedCornerShape(26.dp))
            .padding(4.dp)
            .selectableGroup()
            .semantics { contentDescription = label },
        Arrangement.spacedBy(2.dp),
    ) {
        options.chunked(columns).forEach { line ->
            Row(Modifier.fillMaxWidth(), Arrangement.spacedBy(2.dp)) {
                line.forEach { (value, name) ->
                    val on = value == chosen
                    Box(
                        Modifier
                            .weight(1f)
                            .heightIn(min = 44.dp)
                            .clip(CircleShape)
                            .background(if (on) colors.thumb else Color.Transparent)
                            .selectable(on, role = Role.RadioButton) { choose(value) }
                            .padding(horizontal = 8.dp, vertical = 6.dp),
                        Alignment.Center,
                    ) {
                        Row(horizontalArrangement = Arrangement.spacedBy(6.dp), verticalAlignment = Alignment.CenterVertically) {
                            lead(value)
                            Say(
                                name,
                                Modifier.weight(1f, fill = false),
                                color = if (on) colors.ink else colors.muted,
                                weight = FontWeight.Medium,
                                align = TextAlign.Center,
                                // One word has nowhere to break: large letters shrink it instead.
                                fitted = ' ' !in name,
                            )
                        }
                    }
                }
            }
        }
    }
}

/** A line with a box that is marked or not, the whole of it to touch. */
@Composable
fun Check(
    label: String,
    on: Boolean,
    note: String = "",
    enabled: Boolean = true,
    /** Drawn after the box, as the face of a bot. */
    lead: @Composable () -> Unit = {},
    change: (Boolean) -> Unit = {},
) {
    val colors = LocalColors.current
    val box = RoundedCornerShape(6.dp)
    Row(
        Modifier.fillMaxWidth().heightIn(min = 48.dp).toggleable(on, enabled, Role.Checkbox, onValueChange = change),
        Arrangement.spacedBy(12.dp),
        Alignment.CenterVertically,
    ) {
        Box(
            Modifier
                .alpha(if (enabled) 1f else 0.6f)
                .size(22.dp)
                .background(if (on) colors.blue else Color.Transparent, box)
                .border(2.dp, if (on) colors.blue else colors.outline, box),
            Alignment.Center,
        ) { if (on) Icon(Icons.check, Color.White, size = 14.dp) }
        lead()
        Column(Modifier.weight(1f)) {
            Say(label)
            if (note.isNotEmpty()) Say(note, size = LetterSizes.s13, color = colors.muted)
        }
    }
}

/** One of a list, with the mark of the chosen one. */
@Composable
fun Option(
    text: String,
    on: Boolean,
    choose: () -> Unit,
    modifier: Modifier = Modifier,
    /** What the choice means, under it. */
    note: String = "",
    lead: @Composable () -> Unit = {},
) {
    val colors = LocalColors.current
    Row(
        modifier.fillMaxWidth().heightIn(min = 48.dp).selectable(on, role = Role.RadioButton, onClick = choose),
        Arrangement.spacedBy(12.dp),
        Alignment.CenterVertically,
    ) {
        Box(
            Modifier.size(20.dp).border(2.dp, if (on) colors.blue else colors.outline, CircleShape).padding(5.dp),
        ) { if (on) Box(Modifier.size(10.dp).background(colors.blue, CircleShape)) }
        lead()
        Column(Modifier.weight(1f)) {
            Say(text, lines = 2)
            if (note.isNotEmpty()) Say(note, size = LetterSizes.s13, color = colors.muted)
        }
    }
}

/** A line that leads somewhere, the whole of it to touch, as web/src/ui/LinkRow.svelte. */
@Composable
fun LinkRow(
    title: String,
    detail: String,
    open: () -> Unit,
    modifier: Modifier = Modifier,
    /** Where it leads is outside the app, and the drawing at its end says so. */
    outside: Boolean = false,
    lead: @Composable () -> Unit = {},
    /** Before the drawing at its end, as a mark that something waits. */
    tail: @Composable () -> Unit = {},
) {
    val colors = LocalColors.current
    Row(
        modifier.fillMaxWidth().heightIn(min = 52.dp).clickable(role = Role.Button, onClick = open),
        Arrangement.spacedBy(12.dp),
        Alignment.CenterVertically,
    ) {
        lead()
        Column(Modifier.weight(1f)) {
            Say(title, weight = FontWeight.Medium, lines = 2)
            if (detail.isNotEmpty()) Say(detail, size = LetterSizes.s13, color = colors.muted)
        }
        tail()
        Icon(if (outside) Icons.externalLink else Icons.chevronRight, colors.muted, size = 16.dp)
    }
}

/** Bars side by side, as web/src/ui/Segments.svelte. It says nothing: what it shows is written beside it. */
@Composable
fun Segments(
    lit: List<Boolean>,
    tone: Color,
) {
    val line = LocalColors.current.line
    Row(Modifier.fillMaxWidth(), Arrangement.spacedBy(3.dp)) {
        lit.forEach { reached -> Box(Modifier.weight(1f).height(6.dp).background(if (reached) tone else line, CircleShape)) }
    }
}
