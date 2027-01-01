// What the server says over every screen (web/src/shell/Restarts.svelte, web/src/care): that it is
// being removed, that it is about to start again, why it was out, and that the bots are paused.
package anarchy.app.screens

import anarchy.app.MainActivity
import anarchy.app.graph
import anarchy.app.notify.Notices
import anarchy.app.ui.Button
import anarchy.app.ui.Entry
import anarchy.app.ui.Look
import anarchy.app.ui.Say
import anarchy.app.ui.Sheet
import anarchy.app.ui.stopwatch
import anarchy.app.ui.timeOf
import anarchy.app.ui.workTime
import anarchy.shared.contract.CareCommands
import anarchy.shared.contract.CopyAddress
import anarchy.shared.contract.Removing
import anarchy.shared.contract.Restarting
import anarchy.shared.contract.WasOut
import anarchy.shared.contract.Wire
import anarchy.shared.generated.Art
import anarchy.shared.generated.Icons
import anarchy.shared.generated.LetterSizes
import anarchy.shared.link.LinkState
import anarchy.shared.look.Icon
import anarchy.shared.look.LocalColors
import anarchy.shared.look.LocalWords
import anarchy.shared.look.pageWords
import anarchy.shared.state.TeamState
import android.net.Uri
import androidx.activity.compose.rememberLauncherForActivityResult
import androidx.activity.result.contract.ActivityResultContracts
import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.platform.testTag
import androidx.compose.ui.semantics.LiveRegionMode
import androidx.compose.ui.semantics.liveRegion
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import androidx.lifecycle.compose.LifecycleResumeEffect
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.withContext
import java.io.File
import java.io.IOException

/** How long it usually is out, and from how close a restart is warned about. */
private const val OUT_FOR_MS = 60_000L
private const val RIGHT_AWAY_MS = 2_000L
private const val MINUTE_MS = 60_000L

/** For every owner, on every screen, while the server is being removed, with the way to give up. */
@Composable
internal fun RemovalSheet(
    activity: MainActivity,
    state: TeamState,
    removal: Removing,
) {
    val w = LocalWords.current
    val pages = pageWords()
    val colors = LocalColors.current
    var failure by rememberSaveable { mutableStateOf("") }
    val save =
        rememberLauncherForActivityResult(ActivityResultContracts.CreateDocument("application/octet-stream")) { uri ->
            if (uri != null) takeCopy(activity, uri) { failure = it }
        }
    // Only giving up leaves it: closing it would lose the way to do so.
    Sheet(pages.care_removing_going(state.workspace?.serverName ?: "anarchy"), {}) {
        Failure(failure)
        val at = removal.at
        Say(
            when {
                removal.erasing -> pages.care_removing_erasing
                at != null -> pages.care_removing_erasesIn(stopwatch(at - rememberNow()))
                removal.download -> pages.care_removing_take
                else -> pages.care_removing_copying
            },
            Modifier.semantics { liveRegion = LiveRegionMode.Polite },
        )
        val program = if (removal.programGoes) pages.care_removing_programGoes else pages.care_removing_programStays
        Say(program, size = LetterSizes.s13, color = colors.muted)
        if (removal.erasing) return@Sheet
        if (removal.download) {
            Button(pages.care_removing_takeIt, {
                failure = ""
                save.launch("anarchy.tar.gz")
            }, Modifier.fillMaxWidth(), Look.Strong)
        }
        val look = if (removal.download) Look.Outline else Look.Strong
        Button(pages.care_removing_giveUp, {
            activity.change(CareCommands.giveUpRemoval(), { failure = it })
        }, Modifier.fillMaxWidth(), look)
    }
}

/** Brings the copy made before removing into the file the person chose. */
private fun takeCopy(
    activity: MainActivity,
    into: Uri,
    failed: (String) -> Unit,
) {
    val words = activity.graph.words()
    val lost = words.refusal["notCopied"].orEmpty()
    activity.graph.tell {
        askOnce(CareCommands.downloadCopy()) { reply ->
            val told = reply.body["care"]
            if (told == null) {
                failed(words.refusal[reply.reason] ?: reply.error.orEmpty())
                return@askOnce
            }
            val address = Wire.decodeFromJsonElement(CopyAddress.serializer(), told).address
            activity.graph.tell {
                val held = File(activity.cacheDir, "copy")
                val kept = download(address, held) && withContext(Dispatchers.IO) { activity.copyInto(held, into) }
                held.delete()
                if (!kept) failed(lost)
            }
        }
    }
}

private fun MainActivity.copyInto(
    file: File,
    into: Uri,
): Boolean =
    try {
        contentResolver.openOutputStream(into)?.use { out -> file.inputStream().use { it.copyTo(out) } } != null
    } catch (_: IOException) {
        false
    }

/** The restart that is coming, or why the server was out until a moment ago. */
@Composable
internal fun RestartNews(
    activity: MainActivity,
    state: TeamState,
    modifier: Modifier = Modifier,
) {
    val coming = state.workspace?.restarting
    val wasOut = state.workspace?.wasOut
    // While it is out, the line of the screen says it.
    if (coming != null) {
        if (state.link !is LinkState.Offline) Coming(activity, coming, modifier)
    } else if (wasOut != null && wasOut.at != activity.graph.choices.outRead) {
        Back(activity, wasOut, modifier)
    }
}

@Composable
private fun Coming(
    activity: MainActivity,
    coming: Restarting,
    modifier: Modifier,
) {
    val pages = pageWords()
    var failure by rememberSaveable { mutableStateOf("") }
    val left = coming.at - rememberNow()
    // One that starts right away is not warned about.
    if (left <= RIGHT_AWAY_MS) return
    val minutes = ((left + MINUTE_MS - 1) / MINUTE_MS).toInt()
    val detail = if (coming.update) pages.care_restart_updateIn(minutes) else pages.care_restart_restartIn(minutes)
    Column(modifier, Arrangement.spacedBy(8.dp)) {
        Failure(failure)
        Notice(Icons.refresh, LocalColors.current.blue, pages.care_restart_back(timeOf(coming.at + OUT_FOR_MS)), detail) {
            Button(pages.care_restart_notNow, {
                failure = ""
                activity.change(CareCommands.postponeRestart(), { failure = it })
            }, look = Look.Light, height = 44.dp)
        }
    }
}

@Composable
private fun Back(
    activity: MainActivity,
    wasOut: WasOut,
    modifier: Modifier,
) {
    val pages = pageWords()
    val why = wasOut.why
    val title = why?.let { pages.care_happened_out[it] } ?: pages.care_restart_wasUpdated
    val detail = pages.care_restart_outFor(workTime(wasOut.at - wasOut.from))
    Notice(Icons.server, LocalColors.current.orange, title, detail, modifier) {
        Button(pages.care_restart_gotIt, { activity.graph.choices.outRead(wasOut.at) }, look = Look.Light, height = 44.dp)
    }
}

/** The black pill, with something of the server in it and one button. */
@Composable
private fun Notice(
    art: Art,
    ink: Color,
    title: String,
    detail: String,
    modifier: Modifier = Modifier,
    end: @Composable () -> Unit,
) {
    val colors = LocalColors.current
    Row(
        modifier
            .fillMaxWidth()
            .background(colors.pill, CircleShape)
            .padding(horizontal = 12.dp, vertical = 8.dp)
            .semantics { liveRegion = LiveRegionMode.Polite },
        Arrangement.spacedBy(12.dp),
        Alignment.CenterVertically,
    ) {
        Icon(art, ink, size = 32.dp)
        Column(Modifier.weight(1f)) {
            Say(title, color = Color.White, weight = FontWeight.SemiBold, lines = 2)
            Say(detail, size = LetterSizes.s13, color = colors.pillMuted, lines = 2)
        }
        end()
    }
}

/** Said where one writes while every bot is paused: what is sent waits. */
@Composable
internal fun PausedNotice(
    activity: MainActivity,
    state: TeamState,
) {
    val pages = pageWords()
    var failure by rememberSaveable { mutableStateOf("") }
    Failure(failure)
    Entry(
        pages.care_paused_title,
        pages.care_paused_detail,
        lead = { Icon(Icons.pause, LocalColors.current.orange, size = 24.dp) },
    ) {
        if (state.owns) {
            Button(pages.care_paused_resume, {
                failure = ""
                activity.change(CareCommands.setBotsPaused(false), { failure = it })
            }, height = 44.dp)
        }
    }
}

/** The notice of a backup asked for, by the same tag as the one the server pushes. */
const val COPY_ASKED_NOTICE = "copy-asked"

/** For the owner, on every screen: another server of the account asks for the backup kept on this one. */
@Composable
internal fun CopyAsk(
    activity: MainActivity,
    state: TeamState,
) {
    val asked =
        state.workspace
            ?.anywhere
            ?.copyAsked
            ?.takeIf { state.owns } ?: return
    // Closed without an answer, the other server goes on waiting: coming back to the app asks again.
    var left by remember { mutableStateOf("") }
    LifecycleResumeEffect(Unit) {
        left = ""
        onPauseOrDispose {}
    }
    if (left == asked.id) return
    val pages = pageWords()
    var failure by remember(asked.id) { mutableStateOf("") }

    fun answer(yes: Boolean) =
        activity.change(CareCommands.answerCopyAsk(asked.id, yes), { failure = it }) {
            Notices.cancel(activity, COPY_ASKED_NOTICE)
        }

    Sheet(pages.restore_askTitle, { left = asked.id }) {
        Say(pages.restore_askText(asked.label))
        Say(pages.restore_replaces(asked.label, asked.replaces))
        Failure(failure)
        Row(Modifier.fillMaxWidth().padding(top = 4.dp), Arrangement.spacedBy(8.dp, Alignment.End)) {
            Button(pages.restore_no, { answer(false) }, look = Look.Quiet)
            Button(pages.restore_yes, { answer(true) }, Modifier.testTag("copyAskYes"), Look.Strong)
        }
    }
}
