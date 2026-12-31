// What comes in a file of bots (web/src/sharing/FromFile.svelte, Receive.svelte and Received.svelte):
// from picking it to having it here. A folder of another program first asks what to bring; then
// everything chosen is shown whole before it is accepted.
package anarchy.app.screens

import anarchy.app.MainActivity
import anarchy.app.graph
import anarchy.app.ui.Button
import anarchy.app.ui.Check
import anarchy.app.ui.Look
import anarchy.app.ui.Say
import anarchy.app.ui.Sheet
import anarchy.app.ui.Submit
import anarchy.app.ui.Title
import anarchy.shared.contract.BotCommands
import anarchy.shared.contract.BotSource
import anarchy.shared.contract.BotsRead
import anarchy.shared.contract.PageCommands
import anarchy.shared.contract.ShownBot
import anarchy.shared.contract.ShownSkill
import anarchy.shared.contract.ShownTask
import anarchy.shared.contract.Wire
import anarchy.shared.generated.Art
import anarchy.shared.generated.Icons
import anarchy.shared.generated.LetterSizes
import anarchy.shared.generated.PageWords
import anarchy.shared.generated.Words
import anarchy.shared.look.BotFace
import anarchy.shared.look.LocalColors
import anarchy.shared.look.LocalWords
import anarchy.shared.look.named
import anarchy.shared.look.pageWords
import anarchy.shared.state.newId
import anarchy.shared.things.LARGEST_BOT_FILES
import anarchy.shared.things.Slim
import anarchy.shared.things.isBotFile
import anarchy.shared.things.notesIn
import anarchy.shared.things.problemOfBotFiles
import anarchy.shared.things.slim
import anarchy.shared.things.tooBigToRead
import android.content.ContentResolver
import android.net.Uri
import android.provider.DocumentsContract
import android.provider.OpenableColumns
import androidx.activity.compose.rememberLauncherForActivityResult
import androidx.activity.result.contract.ActivityResultContracts
import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.FlowRow
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.testTag
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.withContext
import okhttp3.RequestBody.Companion.toRequestBody
import java.io.ByteArrayOutputStream
import java.io.InputStream

/** The files read on the phone, or the key of the word for why they cannot be. */
internal class Picked(
    val files: List<Slim> = emptyList(),
    val problem: String? = null,
    val folder: Boolean = false,
)

private class Chosen(
    val path: String,
    val bytes: Long,
    val uri: Uri,
)

private fun ContentResolver.chosen(uri: Uri): Chosen {
    var name = uri.lastPathSegment.orEmpty()
    var size = 0L
    query(uri, arrayOf(OpenableColumns.DISPLAY_NAME, OpenableColumns.SIZE), null, null, null)?.use {
        if (it.moveToFirst()) {
            name = it.getString(0) ?: name
            size = it.getLong(1)
        }
    }
    return Chosen(name, size, uri)
}

private const val MOST_WALKED = 100

/** What a folder holds that may be read, by its path inside what was chosen. */

private fun ContentResolver.within(
    tree: Uri,
    document: String,
    path: String,
    into: MutableList<Chosen>,
) {
    // Past the most that is taken there is nothing to walk for.
    if (into.size > MOST_WALKED) return
    val columns =
        arrayOf(
            DocumentsContract.Document.COLUMN_DOCUMENT_ID,
            DocumentsContract.Document.COLUMN_DISPLAY_NAME,
            DocumentsContract.Document.COLUMN_MIME_TYPE,
            DocumentsContract.Document.COLUMN_SIZE,
        )
    query(DocumentsContract.buildChildDocumentsUriUsingTree(tree, document), columns, null, null, null)?.use {
        while (it.moveToNext()) {
            val id = it.getString(0)
            val name = it.getString(1).orEmpty()
            val under = if (path.isEmpty()) name else "$path/$name"
            if (it.getString(2) == DocumentsContract.Document.MIME_TYPE_DIR) {
                if (name != "node_modules" && name != ".git") within(tree, id, under, into)
            } else if (isBotFile(under)) {
                into += Chosen(under, it.getLong(3), DocumentsContract.buildDocumentUriUsingTree(tree, id))
            }
        }
    }
}

private fun ContentResolver.picked(
    chosen: List<Chosen>,
    folder: Boolean,
): Picked {
    val files = chosen.filter { isBotFile(it.path) }
    problemOfBotFiles(files.map { it.path }, files.sumOf { it.bytes })?.let { return Picked(problem = it, folder = folder) }
    var room = LARGEST_BOT_FILES
    val read =
        files.map { file ->
            // What says no size is still not read past what is taken.
            val bytes = openInputStream(file.uri)?.use { it.readUpTo(room + 1) } ?: ByteArray(0)
            room -= bytes.size
            if (room < 0) return Picked(problem = "tooBig", folder = folder)
            slim(BotSource(file.path, bytes.decodeToString()))
        }
    return if (tooBigToRead(read)) Picked(problem = "tooBig", folder = folder) else Picked(read, folder = folder)
}

private fun InputStream.readUpTo(most: Long): ByteArray {
    val out = ByteArrayOutputStream()
    val part = ByteArray(16 * 1024)
    while (out.size() < most) {
        val read = read(part)
        if (read < 0) break
        out.write(part, 0, read)
    }
    return out.toByteArray()
}

private fun problemSaid(
    pages: PageWords,
    problem: String,
): String =
    when (problem) {
        "newer" -> pages.sharing_problems_newer
        "broken" -> pages.sharing_problems_broken
        "tooBig" -> pages.sharing_problems_tooBig
        "tooMany" -> pages.sharing_problems_tooMany
        "invalid" -> pages.sharing_problems_invalid
        else -> pages.sharing_problems_notOurs
    }

/** The ways in for what comes in a file, and what follows once it is picked. `elsewhere` offers the folder of another program. */
@Composable
internal fun FromFile(
    activity: MainActivity,
    way: Way,
    elsewhere: Boolean,
) {
    val pages = pageWords()
    var picked by remember { mutableStateOf<Picked?>(null) }

    fun read(
        folder: Boolean,
        chosen: ContentResolver.() -> List<Chosen>,
    ) = activity.graph.tell {
        picked =
            withContext(Dispatchers.IO) {
                val resolver = activity.contentResolver
                runCatching { resolver.picked(resolver.chosen(), folder) }.getOrElse { Picked(problem = "notOurs", folder = folder) }
            }
    }
    val files =
        rememberLauncherForActivityResult(ActivityResultContracts.OpenMultipleDocuments()) { uris ->
            if (uris.isNotEmpty()) read(false) { uris.map { chosen(it) } }
        }
    val folder =
        rememberLauncherForActivityResult(ActivityResultContracts.OpenDocumentTree()) { tree ->
            if (tree != null) {
                read(true) { mutableListOf<Chosen>().also { within(tree, DocumentsContract.getTreeDocumentId(tree), "", it) } }
            }
        }
    FlowRow(horizontalArrangement = Arrangement.spacedBy(8.dp), verticalArrangement = Arrangement.spacedBy(8.dp)) {
        Button(pages.sharing_haveFile, { files.launch(arrayOf("*/*")) }, Modifier.testTag("haveFile"))
        if (elsewhere) Button(pages.sharing_fromElsewhere, { folder.launch(null) })
    }
    picked?.let { Receive(activity, way, it) { picked = null } }
}

/** Shows what comes in the files and keeps what the person accepts. */
@Composable
internal fun Receive(
    activity: MainActivity,
    way: Way,
    picked: Picked,
    onClose: () -> Unit,
) {
    val w = LocalWords.current
    val pages = pageWords()
    val colors = LocalColors.current
    var read by remember(picked) { mutableStateOf<BotsRead?>(null) }
    var problem by remember(picked) { mutableStateOf(picked.problem) }
    var failure by remember(picked) { mutableStateOf("") }
    // A folder is chosen from before it is read through.
    var choosing by remember(picked) { mutableStateOf(picked.folder) }
    // One for each bot and then each skill of nobody.
    var taken by remember(picked) { mutableStateOf(emptyList<Boolean>()) }
    var memories by remember(picked) { mutableStateOf(false) }
    var accepting by remember(picked) { mutableStateOf(false) }
    val chosen = taken.indices.filter { taken[it] }
    val count = chosen.size + if (memories) 1 else 0

    LaunchedEffect(picked) {
        if (picked.files.isEmpty()) return@LaunchedEffect
        activity.graph.tell {
            askOnce(BotCommands.readBots(picked.files.map { it.source })) { reply ->
                val told = reply.body["botsRead"]?.let { Wire.decodeFromJsonElement(BotsRead.serializer(), it) }
                if (told == null) {
                    failure = w.refusal[reply.reason] ?: reply.error.orEmpty()
                } else if (told.problem != null) {
                    problem = told.problem
                } else {
                    taken = List(told.bots.size + told.skills.size) { true }
                    // With nothing to turn on, the memories are all there is to bring.
                    memories = !picked.folder || taken.isEmpty()
                    read = told
                }
            }
        }
    }

    fun accept(told: BotsRead) {
        accepting = true
        failure = ""
        val agentId = newId()
        val text = told.memories.takeIf { memories && it.isNotEmpty() }

        fun there() {
            onClose()
            if (chosen.any { it < told.bots.size }) {
                way.go(Place.Page("agentes", agentId))
            } else if (text != null) {
                way.go(Place.Page("sobre"))
            }
        }

        fun keepMemories() {
            if (text == null) return there()
            activity.change(PageCommands.importMemory(text), {
                accepting = false
                failure = it
            }) { there() }
        }
        if (chosen.isEmpty()) return keepMemories()
        activity.graph.tell {
            picked.files.forEach { file ->
                file.carried.forEach { attached ->
                    val bytes = withContext(Dispatchers.Default) { attached.bytes() }
                    attached.id = keepSkillFile(attached.name, bytes.toRequestBody())
                    if (attached.id == null) {
                        accepting = false
                        failure = w.unreachable
                        return@tell
                    }
                }
            }
            activity.change(BotCommands.acceptBots(picked.files.map { it.kept() }, chosen, agentId), {
                accepting = false
                failure = it
            }) { keepMemories() }
        }
    }

    val told = read
    Sheet(if (choosing) pages.sharing_bringTitle else pages.sharing_receiveTitle, onClose) {
        val why = problem
        if (why != null) {
            Failure(problemSaid(pages, why))
        } else if (told == null) {
            if (failure.isEmpty()) Say(pages.settingsPage_loading, color = colors.muted)
        } else if (choosing) {
            told.bots.forEachIndexed { at, bot ->
                val note =
                    if (bot.routines.isEmpty()) pages.sharing_nameAndWay else pages.sharing_nameWayRoutines(bot.routines.size)
                Check(bot.name, taken[at], note) { on -> taken = taken.toMutableList().also { it[at] = on } }
            }
            told.skills.forEachIndexed { at, skill ->
                val here = told.bots.size + at
                Check(skill.name, taken[here], pages.sharing_oneSkill) { on -> taken = taken.toMutableList().also { it[here] = on } }
            }
            if (told.memories.isNotEmpty()) {
                Check(pages.sharing_memories(notesIn(told.memories)), memories, pages.sharing_reviewEach) { memories = it }
            }
            Say(pages.sharing_allOff, size = LetterSizes.s13, color = colors.muted)
        } else {
            Received(w, pages, told, chosen)
            if (memories && told.memories.isNotEmpty()) {
                val said = "${pages.sharing_memories(notesIn(told.memories))}. ${pages.sharing_reviewEach}."
                Say(said, size = LetterSizes.s13, color = colors.muted)
            }
        }
        Failure(failure)
        if (told != null && why == null && choosing) {
            Submit(pages.sharing_bring(count), { choosing = false }, enabled = count > 0)
        } else if (told != null && why == null) {
            Submit(pages.sharing_accept, { accept(told) }, Modifier.testTag("acceptBots"), enabled = !accepting)
        }
        Button(w.cancel, onClose, Modifier.fillMaxWidth(), Look.Quiet)
    }
}

/** Everything chosen, whole. `chosen` counts over the bots first and then the skills of nobody. */
@Composable
private fun Received(
    w: Words,
    pages: PageWords,
    read: BotsRead,
    chosen: List<Int>,
) {
    val colors = LocalColors.current
    val bots = read.bots.filterIndexed { at, _ -> at in chosen }
    val loose = read.skills.filterIndexed { at, _ -> read.bots.size + at in chosen }
    if (read.hidden) Failure(pages.sharing_hidden)
    if (read.long) Failure(pages.sharing_long)
    bots.forEach { bot ->
        Row(horizontalArrangement = Arrangement.spacedBy(14.dp), verticalAlignment = Alignment.CenterVertically) {
            BotFace(bot.shape, colors.named(bot.color), size = 56.dp, state = "resting")
            Column {
                Title(bot.name, size = LetterSizes.s18)
                Say(bot.role, size = LetterSizes.s13, color = colors.muted)
            }
        }
        Knows(pages, bot.skills, bot.way)
        Tasks(w, pages, bot)
    }
    Knows(pages, loose, "")
    if (read.ignored.isNotEmpty()) {
        Say(pages.sharing_ignored(read.ignored.joinToString(", ")), size = LetterSizes.s13, color = colors.muted)
    }
    if (bots.isNotEmpty()) {
        LockNote(bots.singleOrNull()?.let { pages.sharing_noPermission(it.name) } ?: pages.sharing_noPermissions)
    }
}

/** One part of what arrives, and all of it on touch. */
@Composable
private fun Shown(
    art: Art,
    tone: String,
    title: String,
    detail: String,
    action: String,
    content: @Composable () -> Unit,
) {
    val colors = LocalColors.current
    var open by rememberSaveable { mutableStateOf(false) }
    Row(
        Modifier
            .fillMaxWidth()
            .heightIn(min = 60.dp)
            .background(colors.field, RoundedCornerShape(18.dp))
            .padding(horizontal = 14.dp, vertical = 8.dp),
        Arrangement.spacedBy(12.dp),
        Alignment.CenterVertically,
    ) {
        Tile(art, tone)
        Column(Modifier.weight(1f)) {
            Say(title, weight = FontWeight.SemiBold)
            Say(detail, size = LetterSizes.s13, color = colors.muted)
        }
        Button(action, { open = !open }, height = 44.dp)
    }
    if (open) Column(Modifier.padding(horizontal = 14.dp), Arrangement.spacedBy(12.dp)) { content() }
}

@Composable
private fun Knows(
    pages: PageWords,
    skills: List<ShownSkill>,
    way: String,
) {
    if (skills.isEmpty() && way.isEmpty()) return
    val colors = LocalColors.current
    val title = if (skills.isEmpty()) pages.sharing_way else pages.sharing_learned(skills.size)
    Shown(Icons.bookOpen, "blue", title, pages.sharing_readWhole, pages.sharing_read) {
        if (way.isNotEmpty()) {
            Column {
                Say(pages.sharing_way, weight = FontWeight.SemiBold)
                Say(way, size = LetterSizes.s13)
            }
        }
        skills.forEach { skill ->
            Column {
                Say(skill.name, weight = FontWeight.SemiBold)
                Say(skill.about, size = LetterSizes.s13, color = colors.muted)
                Say(skill.text, size = LetterSizes.s13)
                if (skill.files.isNotEmpty()) Say(skill.files.joinToString(", "), size = LetterSizes.s13, color = colors.muted)
            }
        }
    }
}

@Composable
private fun Tasks(
    w: Words,
    pages: PageWords,
    bot: ShownBot,
) {
    val tasks: List<ShownTask> = bot.routines + bot.automations
    if (tasks.isEmpty()) return
    val colors = LocalColors.current
    val count = tasks.size
    val title = if (bot.automations.isEmpty()) pages.sharing_routines(count) else pages.sharing_routinesAndMore(count)
    Shown(Icons.alarmClock, "orange", title, pages.sharing_arriveOff, pages.sharing_see) {
        tasks.forEach { task ->
            Column {
                Say(task.name, weight = FontWeight.SemiBold)
                val set =
                    task.`when`?.let { describeWhen(w, pages, it) }
                        ?: eventWords(pages, task.event.orEmpty()).let { (lead, word) -> "$lead $word".trim() }
                Say(set, size = LetterSizes.s13, color = colors.muted)
                task.tasks.forEach { Say(it, size = LetterSizes.s13) }
            }
        }
    }
}
