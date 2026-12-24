// A form that is the whole screen on a phone (web/src/ui/SideForm.svelte): the name on top, what may
// be changed, then run, remove and save. Leaving with something not saved asks first.
package anarchy.app.screens

import anarchy.app.ui.Button
import anarchy.app.ui.Confirm
import anarchy.app.ui.Field
import anarchy.app.ui.IconButton
import anarchy.app.ui.Look
import anarchy.app.ui.Say
import anarchy.shared.generated.Icons
import anarchy.shared.look.LocalColors
import anarchy.shared.look.LocalWords
import anarchy.shared.look.pageWords
import androidx.activity.compose.BackHandler
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ColumnScope
import androidx.compose.foundation.layout.FlowRow
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.imePadding
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.verticalScroll
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.testTag
import androidx.compose.ui.unit.dp

class FormState(
    val name: String,
    val dirty: Boolean,
    /** Holds back saving, as while something of the form was not chosen. */
    val blocked: Boolean,
    val failure: String?,
    /** Whether the person takes part: who only looks changes nothing. */
    val participates: Boolean,
)

/** What takes something away, asked about first. */
class Removal(
    val name: String,
    val text: String,
    val confirmed: () -> Unit,
)

@Composable
fun SideForm(
    tag: String,
    nameLabel: String,
    form: FormState,
    rename: (String) -> Unit,
    save: () -> Unit,
    leave: () -> Unit,
    run: Pair<String, () -> Unit>?,
    removal: Removal?,
    /** What else is done with it, beside its name. */
    more: @Composable () -> Unit = {},
    /** In place of the name and of the foot: what a page with its own name keeps on top, saving included. */
    top: (@Composable () -> Unit)? = null,
    content: @Composable ColumnScope.() -> Unit,
) {
    val w = LocalWords.current
    val pages = pageWords()
    var leaving by rememberSaveable { mutableStateOf(false) }
    var removing by rememberSaveable { mutableStateOf(false) }

    fun close() {
        if (form.dirty) leaving = true else leave()
    }
    BackHandler(onBack = ::close)
    Column(Modifier.fillMaxSize().imePadding().testTag(tag)) {
        val saving =
            @Composable {
                Button(w.form_save, save, look = Look.Strong, height = 44.dp, enabled = !form.blocked)
            }
        // A row that breaks, so that large letters put a button under instead of cutting it.
        FlowRow(
            Modifier.fillMaxWidth().padding(horizontal = 8.dp, vertical = 6.dp),
            Arrangement.spacedBy(4.dp),
            itemVerticalAlignment = Alignment.CenterVertically,
        ) {
            val back = if (top == null) Icons.chevronLeft else Icons.arrowLeft
            IconButton(back, w.back, ::close, size = 44.dp, drawn = 22.dp)
            if (top == null) {
                Field(form.name, rename, nameLabel, Modifier.weight(1f).testTag("formName"))
                more()
            } else {
                Spacer(Modifier.weight(1f))
                top()
                if (form.participates) saving()
            }
        }
        Column(
            Modifier
                .fillMaxWidth()
                .weight(1f)
                .verticalScroll(rememberScrollState())
                .padding(horizontal = 16.dp, vertical = 4.dp),
            Arrangement.spacedBy(16.dp),
        ) {
            form.failure?.let { Say(it, color = LocalColors.current.red) }
            content()
        }
        if (top == null && form.participates) {
            Row(
                Modifier.fillMaxWidth().padding(horizontal = 16.dp, vertical = 8.dp),
                Arrangement.spacedBy(8.dp),
                Alignment.CenterVertically,
            ) {
                run?.let { (label, chosen) -> Button(label, chosen) }
                if (removal != null) Button(w.remove, { removing = true }, look = Look.Quiet)
                Spacer(Modifier.weight(1f))
                saving()
            }
        }
    }
    if (leaving) {
        Confirm(Icons.trash, pages.form_discardTitle, pages.form_discardText, pages.form_discard, leave, {
            leaving = false
        }, pages.form_keepEditing)
    }
    if (removing && removal != null) {
        Confirm(
            Icons.trash,
            w.form_removeTitle(removal.name),
            removal.text,
            w.form_removeConfirm(removal.name),
            removal.confirmed,
            { removing = false },
        )
    }
}
