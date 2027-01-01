// The notices of the phone in the settings: whether the bot reads them, of which apps, and what came of the
// latest. Not shown by a server that does not take them.
package anarchy.app.screens

import anarchy.app.MainActivity
import anarchy.app.graph
import anarchy.app.ui.Button
import anarchy.app.ui.Card
import anarchy.app.ui.Check
import anarchy.app.ui.Say
import anarchy.app.ui.Sheet
import anarchy.app.ui.Switch
import anarchy.app.ui.Tag
import anarchy.app.ui.Title
import anarchy.shared.contract.KeptNotice
import anarchy.shared.contract.PageCommands
import anarchy.shared.generated.LetterSizes
import anarchy.shared.look.LocalColors
import anarchy.shared.look.LocalWords
import anarchy.shared.look.pageWords
import anarchy.shared.state.PageQuestions
import anarchy.shared.state.TeamState
import android.content.Context
import android.content.pm.LauncherApps
import android.os.Process
import androidx.compose.foundation.Image
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.size
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.produceState
import androidx.compose.runtime.remember
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.ImageBitmap
import androidx.compose.ui.graphics.asImageBitmap
import androidx.compose.ui.platform.testTag
import androidx.compose.ui.unit.dp
import androidx.core.graphics.drawable.toBitmap
import androidx.lifecycle.compose.LifecycleResumeEffect
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.withContext
import kotlinx.serialization.builtins.ListSerializer

private const val ICON_PIXELS = 96

@Composable
internal fun HeardCard(
    activity: MainActivity,
    state: TeamState,
) {
    val w = LocalWords.current
    val colors = LocalColors.current
    val graph = activity.graph
    val heard = graph.heard
    var allowed by remember { mutableStateOf(heard.allowed()) }
    var picking by rememberSaveable { mutableStateOf(false) }
    // Looked at again when the person comes back from the page of Android, and from elsewhere.
    LifecycleResumeEffect(Unit) {
        allowed = heard.allowed()
        graph.tell { read(PageQuestions.phoneNotices) }
        onPauseOrDispose {}
    }
    val kept = state.readAs("phoneNotices", ListSerializer(KeptNotice.serializer())) ?: return
    Card {
        Title(w.app_heardTitle, size = LetterSizes.s16)
        Say(w.app_heardNote, size = LetterSizes.s13, color = colors.muted)
        Switch(w.app_heardOn, heard.on) { on ->
            heard.turn(on)
            if (on && !heard.allowed()) heard.ask(activity)
        }
        if (heard.on) {
            if (!allowed) {
                Failure(if (heard.wasAllowed) w.app_heardTaken else w.app_heardAsk)
                Button(w.app_heardAllow, { heard.ask(activity) }, Modifier.fillMaxWidth().testTag("heardAllow"))
            }
            val many = heard.picked.size
            Say(if (many == 0) w.app_heardNone else w.app_heardChosen(many))
            Button(w.app_heardChoose, { picking = true }, Modifier.fillMaxWidth().testTag("heardChoose"))
        }
        if (kept.isNotEmpty()) {
            Say(w.app_heardDays, size = LetterSizes.s13, color = colors.muted)
            kept.forEach { NoticeLine(activity, it, state.participates) }
        }
    }
    if (picking) Apps(activity) { picking = false }
}

@Composable
private fun NoticeLine(
    activity: MainActivity,
    notice: KeptNotice,
    may: Boolean,
) {
    val w = LocalWords.current
    val pages = pageWords()
    val colors = LocalColors.current
    Column(Modifier.fillMaxWidth(), Arrangement.spacedBy(4.dp)) {
        Say("${notice.app} · ${ago(notice.at)}", size = LetterSizes.s13, color = colors.muted)
        if (notice.title.isNotEmpty()) Say(notice.title)
        if (notice.text.isNotEmpty()) Say(notice.text, size = LetterSizes.s13, lines = 3)
        val became =
            when (notice.became) {
                "expense" -> w.app_heardExpense
                "parcel" -> w.app_heardParcel
                else -> null
            }
        if (became != null) {
            Row(Modifier.fillMaxWidth(), Arrangement.SpaceBetween, Alignment.CenterVertically) {
                Tag(became)
                val item = notice.itemId
                if (item != null && may) {
                    Button(pages.things_undo, { activity.graph.tell { write(PageCommands.undoItem(item)) } })
                }
            }
        }
    }
}

private class Installed(
    val app: String,
    val name: String,
    val icon: ImageBitmap,
)

/** The apps a person opens on this phone, by name, this one apart. */
private fun installed(context: Context): List<Installed> =
    context
        .getSystemService(LauncherApps::class.java)
        .getActivityList(null, Process.myUserHandle())
        .distinctBy { it.applicationInfo.packageName }
        .filter { it.applicationInfo.packageName != context.packageName }
        .map {
            Installed(
                it.applicationInfo.packageName,
                it.label.toString(),
                it.getIcon(0).toBitmap(ICON_PIXELS, ICON_PIXELS).asImageBitmap(),
            )
        }.sortedBy { it.name.lowercase() }

/** Where the apps are picked. None comes picked. */
@Composable
private fun Apps(
    activity: MainActivity,
    close: () -> Unit,
) {
    val w = LocalWords.current
    val heard = activity.graph.heard
    val apps by produceState(emptyList<Installed>()) { value = withContext(Dispatchers.Default) { installed(activity) } }
    Sheet(w.app_heardChoose, close) {
        apps.forEach { one ->
            Check(
                one.name,
                one.app in heard.picked,
                lead = { Image(one.icon, null, Modifier.size(32.dp)) },
            ) { heard.pick(one.app, it) }
        }
    }
}
