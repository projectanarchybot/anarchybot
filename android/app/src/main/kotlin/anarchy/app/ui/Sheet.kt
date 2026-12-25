// What rises from the foot of the screen over a veil, as dialogs and menus do on a phone (web/src/ui).
package anarchy.app.ui

import anarchy.shared.generated.Art
import anarchy.shared.generated.Icons
import anarchy.shared.generated.LetterSizes
import anarchy.shared.look.Icon
import anarchy.shared.look.LocalColors
import anarchy.shared.look.LocalWords
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.gestures.detectTapGestures
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ColumnScope
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.imePadding
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.safeDrawingPadding
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.verticalScroll
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.ExperimentalComposeUiApi
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.platform.testTag
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.paneTitle
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.semantics.testTagsAsResourceId
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import androidx.compose.ui.window.Dialog
import androidx.compose.ui.window.DialogProperties

/** The back gesture and a touch on the veil close it. */
@OptIn(ExperimentalComposeUiApi::class)
@Composable
fun Sheet(
    title: String,
    onClose: () -> Unit,
    /** Shown on top, or only said when the sheet speaks for itself, as a menu. */
    titled: Boolean = true,
    content: @Composable ColumnScope.() -> Unit,
) {
    Dialog(onClose, DialogProperties(usePlatformDefaultWidth = false, decorFitsSystemWindows = false)) {
        Box(
            Modifier
                .fillMaxSize()
                .semantics { testTagsAsResourceId = true }
                .pointerInput(onClose) { detectTapGestures { onClose() } }
                .safeDrawingPadding()
                .imePadding()
                .padding(start = 8.dp, end = 8.dp, top = 40.dp, bottom = 8.dp),
            Alignment.BottomCenter,
        ) {
            Column(
                Modifier
                    .fillMaxWidth()
                    .clip(RoundedCornerShape(40.dp))
                    .background(LocalColors.current.panel)
                    // A touch inside is not a touch on the veil.
                    .pointerInput(Unit) { detectTapGestures {} }
                    .semantics { paneTitle = title }
                    .verticalScroll(rememberScrollState())
                    .padding(20.dp),
                Arrangement.spacedBy(12.dp),
            ) {
                if (titled) Title(title, size = LetterSizes.s18)
                content()
            }
        }
    }
}

private const val NAME_MOST = 100

/** The one way out that does what the sheet is for, the whole width. */
@Composable
fun Submit(
    text: String,
    onClick: () -> Unit,
    modifier: Modifier = Modifier,
    enabled: Boolean = true,
) = Button(text, onClick, modifier.fillMaxWidth(), Look.Strong, 52.dp, enabled)

class Choice(
    val name: String,
    val art: Art? = null,
    /** Takes something away. */
    val danger: Boolean = false,
    val chosen: () -> Unit,
)

/** What can be done with one line of a list. */
@Composable
fun Menu(
    title: String,
    choices: List<Choice>,
    onClose: () -> Unit,
    above: @Composable ColumnScope.() -> Unit = {},
) = Sheet(title, onClose, titled = false) {
    above()
    choices.forEach { choice ->
        Row(
            Modifier
                .fillMaxWidth()
                .heightIn(min = 56.dp)
                .clip(RoundedCornerShape(16.dp))
                // What was chosen is done before the menu goes, which may need to know it.
                .clickable(role = Role.Button) {
                    choice.chosen()
                    onClose()
                }.padding(horizontal = 14.dp),
            Arrangement.spacedBy(14.dp),
            Alignment.CenterVertically,
        ) {
            val ink = if (choice.danger) LocalColors.current.redInk else LocalColors.current.ink
            choice.art?.let { Icon(it, ink, size = 20.dp) }
            Say(choice.name, size = LetterSizes.s16, color = ink, weight = FontWeight.Medium)
        }
    }
}

/** Asks before something that cannot be taken back. */
@Composable
fun Confirm(
    art: Art,
    title: String,
    text: String,
    confirm: String,
    onConfirm: () -> Unit,
    onClose: () -> Unit,
    /** What staying is called, where "cancel" would not say it. */
    stay: String? = null,
) = Sheet(title, onClose, titled = false) {
    val colors = LocalColors.current
    Icon(art, colors.red, size = 44.dp)
    Title(title, size = LetterSizes.s18)
    Say(text, color = colors.muted)
    Button(confirm, {
        onClose()
        onConfirm()
    }, Modifier.fillMaxWidth(), Look.Danger)
    Button(stay ?: LocalWords.current.cancel, onClose, Modifier.fillMaxWidth(), Look.Quiet)
}

/** Asks for a name, or for another one, as web/src/ui/NameDialog.svelte. */
@Composable
fun NameSheet(
    title: String,
    name: String,
    onClose: () -> Unit,
    save: (String) -> Unit,
) {
    val w = LocalWords.current
    var typed by rememberSaveable { mutableStateOf(name) }
    Sheet(title, onClose) {
        Field(typed, { typed = it.take(NAME_MOST) }, w.form_name, Modifier.testTag("nameText"))
        Submit(w.form_save, {
            onClose()
            save(typed.trim())
        }, Modifier.testTag("nameSave"), enabled = typed.isNotBlank())
    }
}

/** One of a few, shown as what is chosen: a touch opens them all, as a list of the web. */
@Composable
fun Pick(
    name: String,
    options: List<Pair<String, String>>,
    chosen: String,
    modifier: Modifier = Modifier,
    /** What shows before anything is chosen. */
    unchosen: String = name,
    /** Drawn before what is chosen, as the face of a bot. */
    lead: (@Composable () -> Unit)? = null,
    /** Drawn before each of what is offered. */
    mark: @Composable (String) -> Unit = {},
    choose: (String) -> Unit,
) {
    var open by rememberSaveable { mutableStateOf(false) }
    val shown = options.find { it.first == chosen }?.second.orEmpty()
    val colors = LocalColors.current
    val shape = RoundedCornerShape(14.dp)
    // A field with an arrow, as every such choice of the web (`control`): not a button.
    Row(
        modifier
            .fillMaxWidth()
            .heightIn(min = 48.dp)
            .clip(shape)
            .background(colors.field)
            .border(1.dp, colors.outline, shape)
            .clickable(role = Role.DropdownList) { open = true }
            .semantics { contentDescription = "$name: $shown" }
            .padding(horizontal = 16.dp, vertical = 8.dp),
        Arrangement.spacedBy(10.dp),
        Alignment.CenterVertically,
    ) {
        lead?.invoke()
        Say(shown.ifEmpty { unchosen }, Modifier.weight(1f))
        Icon(Icons.chevronDown, colors.muted, size = 16.dp)
    }
    if (open) {
        Sheet(name, { open = false }) {
            options.forEach { (value, text) ->
                Option(text, value == chosen, {
                    choose(value)
                    open = false
                }, lead = { mark(value) })
            }
        }
    }
}
