// Taking a bot elsewhere (web/src/sharing/TakeAlong.svelte and TakeTeam.svelte): a copy here, or a
// file sent by the share sheet of the phone. What never goes along is said.
package anarchy.app.screens

import anarchy.app.MainActivity
import anarchy.app.graph
import anarchy.app.ui.Button
import anarchy.app.ui.Check
import anarchy.app.ui.Say
import anarchy.app.ui.Sheet
import anarchy.app.ui.Submit
import anarchy.shared.contract.Agent
import anarchy.shared.contract.BotCommands
import anarchy.shared.contract.BotDownload
import anarchy.shared.contract.Command
import anarchy.shared.contract.Wire
import anarchy.shared.generated.Icons
import anarchy.shared.generated.LetterSizes
import anarchy.shared.look.BotFace
import anarchy.shared.look.Icon
import anarchy.shared.look.LocalColors
import anarchy.shared.look.LocalWords
import anarchy.shared.look.named
import anarchy.shared.look.pageWords
import anarchy.shared.state.TeamState
import anarchy.shared.state.newId
import android.content.ClipData
import android.content.Intent
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Row
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.unit.dp
import androidx.core.content.FileProvider
import java.io.File

/** As many bots as one file brings back. */
private const val MOST_BOTS = 20

/** A line with a lock: what is never taken or given. */
@Composable
internal fun LockNote(text: String) {
    val colors = LocalColors.current
    Row(horizontalArrangement = Arrangement.spacedBy(12.dp), verticalAlignment = Alignment.Top) {
        Icon(Icons.lock, colors.muted, size = 18.dp)
        Say(text, size = LetterSizes.s13, color = colors.muted)
    }
}

/** The name of a file of bots, as web/src/lib/download.ts makes it. */
internal fun botFileName(
    name: String,
    fallback: String,
): String = name.replace(Regex("""[^\p{L}\p{N} _-]"""), "").trim().ifEmpty { fallback } + ".bot.json"

/** Writes the file of bots and hands it to whatever the person sends it with. Only the last one stays. */
private fun sendOut(
    activity: MainActivity,
    name: String,
    text: String,
) {
    val folder =
        File(activity.cacheDir, "shared").apply {
            deleteRecursively()
            mkdirs()
        }
    val file = File(folder, name).apply { writeText(text) }
    val uri = FileProvider.getUriForFile(activity, "${activity.packageName}.files", file)
    val send =
        Intent(Intent.ACTION_SEND)
            .setType("application/json")
            .putExtra(Intent.EXTRA_STREAM, uri)
            .addFlags(Intent.FLAG_GRANT_READ_URI_PERMISSION)
    send.clipData = ClipData.newRawUri(name, uri)
    activity.startActivity(Intent.createChooser(send, null))
}

/** Asks the server for a file of bots and tells what came, or why none did. */
private fun askFile(
    activity: MainActivity,
    command: Command,
    failed: (String) -> Unit,
    told: (BotDownload) -> Unit,
) {
    val words = activity.graph.words()
    activity.graph.tell {
        askOnce(command) { reply ->
            val file = reply.body["botDownload"]
            if (file == null) {
                failed(words.refusal[reply.reason] ?: reply.error.orEmpty())
            } else {
                told(Wire.decodeFromJsonElement(BotDownload.serializer(), file))
            }
        }
    }
}

@Composable
internal fun BotDuplicate(
    activity: MainActivity,
    bot: Agent,
    onClose: () -> Unit,
    failed: (String) -> Unit,
    made: (String) -> Unit,
) {
    val pages = pageWords()
    var has by remember { mutableStateOf<BotDownload?>(null) }
    var skills by rememberSaveable { mutableStateOf(true) }
    var tasks by rememberSaveable { mutableStateOf(true) }
    LaunchedEffect(bot.id) { askFile(activity, BotCommands.botFile(listOf(bot.id)), failed) { has = it } }
    val learned = has?.skills ?: 0
    val arranged = has?.tasks ?: 0
    val knows = skills && learned > 0
    val does = tasks && arranged > 0
    Sheet(pages.sharing_alongTitle(bot.name), onClose) {
        Check(pages.sharing_face, on = true, enabled = false)
        Check(
            pages.sharing_knows,
            knows,
            has?.let { pages.sharing_learned(it.skills) }.orEmpty(),
            learned > 0,
        ) { skills = it }
        Check(
            pages.sharing_tasks,
            does,
            has?.let { pages.sharing_arriveOffCount(it.tasks) }.orEmpty(),
            arranged > 0,
        ) { tasks = it }
        LockNote(pages.sharing_never)
        Submit(pages.sharing_download, {
            onClose()
            askFile(activity, BotCommands.botFile(listOf(bot.id), knows, does), failed) {
                sendOut(activity, botFileName(it.name, "bot"), it.text)
            }
        }, enabled = has != null)
        Button(pages.sharing_duplicate, {
            onClose()
            val id = newId()
            activity.change(BotCommands.duplicateBot(bot.id, id, knows, does), failed) { made(id) }
        }, enabled = has != null)
    }
}

/** The whole team in one file: all go at first, and past the most one file takes the rest wait. */
@Composable
internal fun TakeTeam(
    activity: MainActivity,
    state: TeamState,
    team: List<Agent>,
    onClose: () -> Unit,
    failed: (String) -> Unit,
) {
    val w = LocalWords.current
    val pages = pageWords()
    val colors = LocalColors.current
    var out by rememberSaveable { mutableStateOf(team.drop(MOST_BOTS).joinToString(",") { it.id }) }
    val left = out.split(',').filter { it.isNotEmpty() }
    val going = team.map { it.id }.filter { it !in left }
    Sheet(pages.sharing_teamTitle, onClose) {
        team.forEach { bot ->
            Check(
                bot.name,
                bot.id !in left,
                if (state.advanced) bot.role else "",
                bot.id !in left || going.size < MOST_BOTS,
                lead = { BotFace(bot.shape, colors.named(bot.color), size = 36.dp) },
            ) { on -> out = (if (on) left - bot.id else left + bot.id).joinToString(",") }
        }
        LockNote(pages.sharing_teamNever)
        Submit(pages.sharing_downloadBots(going.size), {
            onClose()
            askFile(activity, BotCommands.botFile(going), failed) {
                sendOut(activity, botFileName(pages.sharing_teamFile, "bots"), it.text)
            }
        }, enabled = going.isNotEmpty())
        Button(w.cancel, onClose)
    }
}
