// The versions of this app and of the server, as drawn: the card of the settings, the window of what
// changed, and the two screens that stand in for the app when the two no longer understand each other.
package anarchy.app.screens

import anarchy.app.MainActivity
import anarchy.app.graph
import anarchy.app.ui.Button
import anarchy.app.ui.Card
import anarchy.app.ui.Look
import anarchy.app.ui.Say
import anarchy.app.ui.Sheet
import anarchy.app.ui.Tag
import anarchy.app.ui.Title
import anarchy.app.update.ChangeNote
import anarchy.app.update.Offer
import anarchy.app.update.Stage
import anarchy.app.update.Trouble
import anarchy.app.update.Updating
import anarchy.app.update.isNewer
import anarchy.shared.generated.Art
import anarchy.shared.generated.Icons
import anarchy.shared.generated.LetterSizes
import anarchy.shared.generated.Words
import anarchy.shared.look.Icon
import anarchy.shared.look.LocalColors
import anarchy.shared.look.LocalWords
import anarchy.shared.look.named
import anarchy.shared.look.pageWords
import anarchy.shared.state.TeamState
import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ColumnScope
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.verticalScroll
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.platform.testTag
import androidx.compose.ui.semantics.LiveRegionMode
import androidx.compose.ui.semantics.ProgressBarRangeInfo
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.liveRegion
import androidx.compose.ui.semantics.progressBarRangeInfo
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.unit.dp
import kotlinx.coroutines.delay
import kotlinx.coroutines.launch

private const val MEGABYTE = 1_000_000L

/** How long a server may take to come back updated before the person is told it did not. */
private const val SERVER_WAIT_MS = 5 * 60_000L

private const val ACCEPTED = 202
private const val UNAUTHORIZED = 401
private const val FORBIDDEN = 403
private const val CONFLICT = 409

/** What the card shows: what was told and how far getting it has come. */
data class Versions(
    val mine: String,
    val offer: Offer? = null,
    /** Whether a newer app can be got now. */
    val ready: Boolean = false,
    val stage: Stage = Stage.Idle,
    /** The version of the server, as it said on coming in. */
    val server: String? = null,
)

class Buttons(
    /** `agreed` once the person said yes to downloading on a paid network. */
    val update: (agreed: Boolean) -> Unit,
    val stop: () -> Unit,
    val allow: () -> Unit,
    /** Puts away a question that was not said yes to. */
    val dismiss: () -> Unit,
)

fun Updating.shown(server: String?) = Versions(mine, offer, ready, stage, server)

fun Updating.buttons(activity: MainActivity) = Buttons({ get(activity, it) }, ::stop, { allow(activity) }, ::stop)

/** The card "Versão" of the settings. */
@Composable
fun VersionCard(
    activity: MainActivity,
    state: TeamState,
) {
    val updating = activity.graph.updating
    val session = activity.graph.session ?: return
    LaunchedEffect(state.serverVersion) { updating.look(session) }
    VersionCard(updating.shown(state.serverVersion), updating.buttons(activity))
}

@Composable
fun VersionCard(
    versions: Versions,
    buttons: Buttons,
) {
    val w = LocalWords.current
    val pages = pageWords()
    val colors = LocalColors.current
    var reading by rememberSaveable { mutableStateOf(false) }
    val found = versions.offer?.version?.takeIf { isNewer(it, versions.mine) }
    val notes =
        versions.offer
            ?.changes
            ?.said(w.language)
            .orEmpty()
    Card(Modifier.testTag("versions")) {
        Title(w.app_version_title, size = LetterSizes.s16)
        Column(verticalArrangement = Arrangement.spacedBy(2.dp)) {
            Say(w.app_version_thisApp, weight = FontWeight.Medium)
            val ready = if (versions.ready) found?.let(w::app_version_ready) ?: w.app_version_readyUnnamed else null
            Say(listOfNotNull(pages.general_version(versions.mine), ready).joinToString(". "), size = LetterSizes.s13, color = colors.muted)
            if (versions.ready && notes.isNotEmpty()) {
                Box(Modifier.heightIn(min = 44.dp).clickable(role = Role.Button) { reading = true }, Alignment.CenterStart) {
                    Say(pages.general_changed, size = LetterSizes.s13, color = colors.blue, weight = FontWeight.Medium)
                }
            }
        }
        if (versions.ready || versions.stage != Stage.Idle) Getting(versions, buttons)
        val server = versions.server ?: return@Card
        Box(Modifier.fillMaxWidth().height(1.dp).background(colors.line))
        Row(Modifier.fillMaxWidth(), Arrangement.spacedBy(12.dp), Alignment.CenterVertically) {
            Column(Modifier.weight(1f), Arrangement.spacedBy(2.dp)) {
                Say(w.app_version_server, weight = FontWeight.Medium)
                Say(pages.general_version(server), size = LetterSizes.s13, color = colors.muted)
            }
            // Only when the server told that it knows of no later one.
            if (versions.offer != null && versions.offer.newer == null) Tag(pages.general_upToDate, "green", dot = true)
        }
    }
    if (reading) {
        val version = found ?: versions.offer?.version.orEmpty()
        ChangesSheet(version, notes, { reading = false }) { buttons.update(false) }
    }
}

/** The button that gets the newer app, and in its place how far that has come or why it did not. */
@Composable
private fun Getting(
    versions: Versions,
    buttons: Buttons,
    waiting: Boolean = false,
) {
    val w = LocalWords.current
    val pages = pageWords()
    val colors = LocalColors.current
    val main: @Composable (String) -> Unit = { text ->
        Button(text, { buttons.update(false) }, Modifier.fillMaxWidth().testTag("updateApp"), Look.Strong, enabled = !waiting)
    }
    Column(
        Modifier.fillMaxWidth().semantics { liveRegion = LiveRegionMode.Polite },
        Arrangement.spacedBy(10.dp),
    ) {
        when (val stage = versions.stage) {
            Stage.Idle -> main(w.app_version_update)
            is Stage.Downloading -> Downloading(versions.offer?.version.orEmpty(), stage, buttons.stop)
            Stage.Installing -> Say(w.app_version_installing, color = colors.muted)
            is Stage.Metered -> {
                Say(w.app_version_metered(megabytes(stage.bytes)))
                Button(w.app_version_download, { buttons.update(true) }, Modifier.fillMaxWidth(), Look.Strong)
                Button(pages.general_notNow, buttons.dismiss, Modifier.fillMaxWidth(), Look.Quiet)
            }
            Stage.Permission -> {
                Say(w.app_version_permission)
                Button(w.app_version_allow, buttons.allow, Modifier.fillMaxWidth(), Look.Strong)
                Button(pages.general_notNow, buttons.dismiss, Modifier.fillMaxWidth(), Look.Quiet)
            }
            is Stage.Failed -> {
                Failure(w.said(stage))
                // Trying again would meet the same no.
                if (stage.why != Trouble.Forbidden && stage.why != Trouble.NoOffer) main(w.app_version_again)
            }
        }
    }
}

private fun Words.said(failed: Stage.Failed) =
    when (failed.why) {
        Trouble.Network -> app_version_network
        Trouble.NoRoom -> app_version_noRoom(megabytes(failed.bytes))
        Trouble.Refused -> app_version_refused
        Trouble.Forbidden -> app_version_forbidden
        Trouble.BadFile -> app_version_badFile
        Trouble.NotInstalled -> app_version_notInstalled
        Trouble.NoOffer -> app_version_noOffer
    }

private fun megabytes(bytes: Long) = ((bytes + MEGABYTE - 1) / MEGABYTE).toInt()

@Composable
private fun Downloading(
    version: String,
    stage: Stage.Downloading,
    stop: () -> Unit,
) {
    val w = LocalWords.current
    val colors = LocalColors.current
    val done = if (stage.total > 0) (stage.done.toFloat() / stage.total).coerceIn(0f, 1f) else 0f
    Say(w.app_version_downloading(version), weight = FontWeight.Medium)
    Box(
        Modifier
            .fillMaxWidth()
            .height(8.dp)
            .clip(CircleShape)
            .background(colors.field)
            .semantics { progressBarRangeInfo = ProgressBarRangeInfo(done, 0f..1f) },
    ) { Box(Modifier.fillMaxWidth(done).height(8.dp).background(colors.blue, CircleShape)) }
    Row(Modifier.fillMaxWidth(), Arrangement.spacedBy(12.dp), Alignment.CenterVertically) {
        val told = w.app_version_downloaded((stage.done / MEGABYTE).toInt(), megabytes(stage.total))
        Say(told, Modifier.weight(1f), LetterSizes.s13, colors.muted)
        Button(w.app_version_stop, stop, look = Look.Quiet, height = 44.dp)
    }
}

/** The drawing and the colour of each thing a release says it brought, as ChangesDialog.svelte. */
private val DRAWN: Map<String, Pair<Art, String>> =
    mapOf(
        "bell" to (Icons.bell to "orange"),
        "calendar" to (Icons.calendar to "red"),
        "chat" to (Icons.messageCircle to "blue"),
        "clock" to (Icons.clock to "blue"),
        "file" to (Icons.fileText to "orange"),
        "folder" to (Icons.folder to "yellow"),
        "globe" to (Icons.globe to "blue"),
        "image" to (Icons.image to "pink"),
        "lock" to (Icons.lock to "green"),
        "mail" to (Icons.mail to "blue"),
        "mic" to (Icons.mic to "violet"),
        "phone" to (Icons.phone to "green"),
        "shield" to (Icons.shield to "green"),
        "users" to (Icons.users to "violet"),
        "other" to (Icons.sparkle to "violet"),
    )

@Composable
private fun ChangesSheet(
    version: String,
    notes: List<ChangeNote>,
    onClose: () -> Unit,
    update: () -> Unit,
) {
    val w = LocalWords.current
    val pages = pageWords()
    val colors = LocalColors.current
    Sheet(pages.general_changedIn(version), onClose) {
        notes.forEach { note ->
            val (art, tone) = DRAWN[note.icon] ?: DRAWN.getValue("other")
            Row(horizontalArrangement = Arrangement.spacedBy(12.dp)) {
                Icon(art, colors.named(tone), size = 32.dp)
                Column(Modifier.weight(1f)) {
                    Say(note.title, size = LetterSizes.s14, weight = FontWeight.SemiBold)
                    Say(note.text, size = LetterSizes.s13, color = colors.muted)
                }
            }
        }
        Button(pages.general_update, {
            onClose()
            update()
        }, Modifier.fillMaxWidth(), Look.Strong)
        Button(pages.general_notNow, onClose, Modifier.fillMaxWidth(), Look.Quiet)
    }
}

/** A screen that is all there is to do: what is wrong, and at its foot the way out. */
@Composable
private fun Standing(
    art: Art,
    tone: String,
    title: String,
    text: String,
    foot: @Composable ColumnScope.() -> Unit,
) {
    val colors = LocalColors.current
    Column(Modifier.fillMaxSize().padding(24.dp), Arrangement.spacedBy(12.dp), Alignment.CenterHorizontally) {
        // Large letters scroll: the buttons below stay where the finger is.
        Column(
            Modifier.weight(1f).fillMaxWidth().verticalScroll(rememberScrollState()),
            Arrangement.spacedBy(16.dp, Alignment.CenterVertically),
            Alignment.CenterHorizontally,
        ) {
            Icon(art, colors.named(tone), size = 72.dp)
            Title(title, size = LetterSizes.s22)
            Say(text, size = LetterSizes.s16, color = colors.muted, align = TextAlign.Center)
        }
        foot()
    }
}

/** "Atualize o app". */
@Composable
fun AppOld(activity: MainActivity) {
    val updating = activity.graph.updating
    val session = activity.graph.session ?: return
    LaunchedEffect(session) { updating.look(session) }
    AppOld(updating.shown(null), updating.buttons(activity), updating.looking)
}

@Composable
fun AppOld(
    versions: Versions,
    buttons: Buttons,
    looking: Boolean = false,
) {
    val w = LocalWords.current
    Standing(Icons.smartphone, "blue", w.app_version_appOldTitle, w.app_version_appOldText) {
        Getting(versions, buttons, looking)
    }
}

/** "Atualize o servidor", with who looks after it able to do so from here. */
@Composable
fun ServerOld(
    activity: MainActivity,
    name: String?,
    state: TeamState,
) {
    val session = activity.graph.session ?: return
    val scope = rememberCoroutineScope()
    // What the server answered, or `-1` when it never got there. What is still being asked is not
    // kept: a screen made again no longer waits for that answer.
    var asked by rememberSaveable { mutableStateOf<Int?>(null) }
    var asking by remember { mutableStateOf(false) }
    var late by rememberSaveable { mutableStateOf(false) }
    LaunchedEffect(asked) {
        if (asked != ACCEPTED) return@LaunchedEffect
        delay(SERVER_WAIT_MS)
        late = true
    }
    ServerOld(name, state.owns, if (asking) 0 else asked, late) {
        asking = true
        late = false
        scope.launch {
            asked = session.askUpdate() ?: -1
            asking = false
        }
    }
}

@Composable
fun ServerOld(
    name: String?,
    /** Whether this may be who looks after the server. */
    owner: Boolean,
    /** `0` while the server is being asked. */
    asked: Int?,
    late: Boolean,
    update: () -> Unit,
) {
    val w = LocalWords.current
    val colors = LocalColors.current
    val text = name?.let(w::app_version_serverOldText) ?: w.app_version_serverOldUnnamed
    Standing(Icons.server, "orange", w.app_version_serverOldTitle, text) {
        val updating = asked == 0 || (asked == ACCEPTED && !late)
        Failure(
            when {
                asked == null || updating -> ""
                asked == UNAUTHORIZED || asked == FORBIDDEN -> w.app_version_askCarer
                asked == CONFLICT -> w.app_version_serverBusy
                else -> w.app_version_serverFailed
            },
        )
        if (owner) {
            val label = if (updating) w.app_version_updatingServer else w.app_version_updateServer
            Button(label, update, Modifier.fillMaxWidth().testTag("updateServer"), Look.Strong, enabled = !updating)
        }
        Say(w.app_version_askCarer, size = LetterSizes.s13, color = colors.muted, align = TextAlign.Center)
    }
}
