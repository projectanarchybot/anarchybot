// The files of the person on a phone (web/src/files): the folders, the files and what was done to
// one. Its content is opened by the app of the phone that reads its kind.
package anarchy.app.screens

import anarchy.app.MainActivity
import anarchy.app.graph
import anarchy.app.ui.Button
import anarchy.app.ui.Choice
import anarchy.app.ui.Field
import anarchy.app.ui.IconButton
import anarchy.app.ui.Look
import anarchy.app.ui.Menu
import anarchy.app.ui.NameSheet
import anarchy.app.ui.Say
import anarchy.app.ui.Sheet
import anarchy.app.ui.Submit
import anarchy.app.ui.shortDay
import anarchy.app.ui.timeOf
import anarchy.shared.contract.Command
import anarchy.shared.contract.FileEntry
import anarchy.shared.contract.FileFolder
import anarchy.shared.contract.FileList
import anarchy.shared.contract.PageCommands
import anarchy.shared.contract.ShelfChange
import anarchy.shared.generated.Art
import anarchy.shared.generated.Icons
import anarchy.shared.generated.LetterSizes
import anarchy.shared.generated.PageWords
import anarchy.shared.generated.Words
import anarchy.shared.glance.locale
import anarchy.shared.look.BotFace
import anarchy.shared.look.BrandMark
import anarchy.shared.look.Icon
import anarchy.shared.look.LocalColors
import anarchy.shared.look.LocalWords
import anarchy.shared.look.brandOf
import anarchy.shared.look.named
import anarchy.shared.look.pageWords
import anarchy.shared.state.PageQuestions
import anarchy.shared.state.TeamState
import anarchy.shared.state.after
import anarchy.shared.state.newId
import anarchy.shared.things.fileSize
import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.lazy.items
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
import androidx.compose.ui.draw.clip
import androidx.compose.ui.draw.shadow
import androidx.compose.ui.platform.testTag
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import kotlinx.serialization.builtins.ListSerializer
import java.time.Instant
import java.time.LocalDate
import java.time.ZoneId
import java.time.format.TextStyle
import java.time.temporal.ChronoUnit

private const val WEEK_DAYS = 7L
private const val INDENT = 16

/** The places outside the web offers to link, by the names of their makers. */
private val ELSEWHERE = listOf("google-drive" to "Google Drive", "onedrive" to "OneDrive")

private val SHEETS = Regex("\\.(xlsx|xlsm|csv|tsv)$", RegexOption.IGNORE_CASE)
private val TEXTS = Regex("\\.(txt|md|markdown|json|log|xml|yaml|yml|toml|ini)$", RegexOption.IGNORE_CASE)
private val ENDING = Regex("(?<=.)\\.[A-Za-z0-9]{1,8}$")

/** What a file is, which says how it is drawn. */
private class Sort(
    val name: String,
    val icon: Art,
    val tone: String,
)

private fun sortOf(file: FileEntry): Sort =
    when {
        file.kind == "image" -> Sort("picture", Icons.image, "orange")
        SHEETS.containsMatchIn(file.name) -> Sort("sheet", Icons.fileText, "green")
        file.extension == "pdf" -> Sort("pdf", Icons.fileText, "red")
        TEXTS.containsMatchIn(file.name) -> Sort("text", Icons.fileText, "blue")
        else -> Sort("other", Icons.fileText, "field")
    }

/** The name without its ending, which the drawing and the line under it already tell. */
private fun titleOf(name: String): String = name.replace(ENDING, "")

private fun PageWords.sort(of: String): String =
    when (of) {
        "picture" -> shelf_picture
        "sheet" -> shelf_sheet
        "pdf" -> shelf_pdf
        "text" -> shelf_text
        else -> shelf_other
    }

/** Who did it: a bot, "você" for who looks, or another person. */
private fun authorName(
    state: TeamState,
    pages: PageWords,
    person: String? = null,
    agent: String? = null,
): String {
    if (agent != null) return state.agent(agent).name.ifEmpty { pages.shelf_someone }
    if (person == null || person == state.me) return pages.shelf_you
    return state.workspace
        ?.people
        ?.find { it.id == person }
        ?.name ?: pages.shelf_someone
}

private fun dayAt(at: Long): LocalDate = Instant.ofEpochMilli(at).atZone(ZoneId.systemDefault()).toLocalDate()

/** "hoje", "ontem", the day of the week within one, or the date. */
private fun dayWord(
    w: Words,
    pages: PageWords,
    at: Long,
): String {
    val day = dayAt(at)
    val days = ChronoUnit.DAYS.between(day, LocalDate.now())
    return when {
        days == 0L -> pages.things_today.lowercase(w.locale)
        days == 1L -> pages.things_yesterday.lowercase(w.locale)
        days < WEEK_DAYS -> day.dayOfWeek.getDisplayName(TextStyle.FULL, w.locale)
        else -> w.shortDay(day)
    }
}

@Composable
private fun lineOf(
    state: TeamState,
    file: FileEntry,
): String {
    val w = LocalWords.current
    val pages = pageWords()
    val sort = sortOf(file).name
    val kind = pages.sort(sort)
    if (sort == "picture" && file.made && file.agentId != null) {
        return "$kind, ${pages.shelf_madeBy(authorName(state, pages, agent = file.agentId))}"
    }
    val person = file.changedBy?.person
    val agent = file.changedBy?.agent
    val together = person != null && agent != null
    val authors =
        if (together) pages.shelf_both(authorName(state, pages, person), authorName(state, pages, agent = agent)) else null
    val day = dayWord(w, pages, file.at)
    val whenIt = if (!together && dayAt(file.at) == LocalDate.now()) "$day, ${timeOf(file.at)}" else day
    return listOfNotNull(kind, file.pages?.let(pages::shelf_pages), authors, whenIt).joinToString(", ")
}

/** The folders as a tree read from top to bottom, each with how deep it is. */
private fun treeOf(
    folders: List<FileFolder>,
    parent: String? = null,
    depth: Int = 0,
): List<Pair<FileFolder, Int>> = folders.filter { it.parent == parent }.flatMap { listOf(it to depth) + treeOf(folders, it.id, depth + 1) }

@Composable
fun FilesScreen(
    activity: MainActivity,
    state: TeamState,
    way: Way,
) {
    Secret(activity)
    val w = LocalWords.current
    val pages = pageWords()
    val colors = LocalColors.current
    var words by rememberSaveable { mutableStateOf("") }
    var folderId by rememberSaveable { mutableStateOf<String?>(null) }
    var opened by rememberSaveable { mutableStateOf<String?>(null) }
    var naming by rememberSaveable(stateSaver = wired(FileFolder.serializer())) { mutableStateOf<FileFolder?>(null) }
    var creating by rememberSaveable { mutableStateOf(false) }
    var options by rememberSaveable(stateSaver = wired(FileFolder.serializer())) { mutableStateOf<FileFolder?>(null) }
    var moving by rememberSaveable(stateSaver = wired(FileEntry.serializer())) { mutableStateOf<FileEntry?>(null) }
    var elsewhere by rememberSaveable { mutableStateOf<String?>(null) }
    val search = words.trim()
    LaunchedEffect(state.workspace?.filesRev, state.workspace?.itemsRev, search) {
        activity.graph.tell {
            read(PageQuestions.files)
            if (search.isNotEmpty()) read(PageQuestions.foundFiles(search))
        }
    }
    val all =
        remember(state.read["fileList"], state.writes) { state.readAs("fileList", FileList.serializer())?.after(state.writes) }
    val found = remember(state.read["foundFiles"]) { state.readAs("foundFiles", FileList.serializer()) }
    val folders = all?.folders.orEmpty()
    val folder = folders.find { it.id == folderId }
    val shown =
        if (search.isEmpty()) {
            all?.files.orEmpty().filter { folder == null || it.folder == folder.id }
        } else {
            found?.files.orEmpty()
        }
    val adding = rememberAdding(activity) { name, body -> keepDocument(name, body, folderId) }

    fun send(command: Command) = activity.graph.tell { write(command) }

    val actions =
        @Composable {
            if (state.participates) {
                Button(
                    if (adding.busy) pages.shelf_bringing else pages.shelf_bring,
                    adding.choose,
                    Modifier.testTag("bringFile"),
                    height = 44.dp,
                    enabled = !adding.busy,
                    icon = Icons.arrowUp,
                )
            }
        }
    PageList(activity, state, way, "arquivos", "files", actions, 2) {
        item { Field(words, { words = it }, pages.shelf_search, leading = Icons.search, ring = colors.line) }
        item { Failure(adding.failure.let { if (it == "offline") w.pill_offline else w.refusal[it] ?: it }) }
        item {
            Row(Modifier.fillMaxWidth().padding(start = 10.dp), verticalAlignment = Alignment.CenterVertically) {
                Say(pages.shelf_yours, Modifier.weight(1f), LetterSizes.s13, colors.muted, FontWeight.Medium)
                IconButton(Icons.folderPlus, pages.shelf_newFolder, { creating = true }, Modifier.testTag("newFolder"), size = 44.dp)
            }
        }
        item { FolderLine(pages.shelf_all, all?.total ?: 0, folder == null, 0, { folderId = null }) }
        items(treeOf(folders), key = { "folder-${it.first.id}" }) { (one, depth) ->
            FolderLine(one.name, one.count, folder?.id == one.id, depth, { folderId = one.id }) {
                IconButton(Icons.ellipsis, pages.shelf_folderOptions(one.name), { options = one }, size = 44.dp)
            }
        }
        item { Box(Modifier.padding(start = 10.dp, top = 8.dp, bottom = 4.dp)) { Heading(pages.shelf_elsewhere) } }
        items(ELSEWHERE, key = { "elsewhere-${it.first}" }) { (known, place) ->
            ElsewhereLine(known, place, pages.shelf_link) { elsewhere = place }
        }
        if (all != null && shown.isEmpty() && (search.isEmpty() || found != null)) {
            item {
                Say(
                    if (search.isEmpty()) pages.shelf_empty else pages.shelf_nothingFound,
                    Modifier.padding(horizontal = 12.dp, vertical = 16.dp),
                    color = colors.muted,
                )
            }
        }
        item { Spacer(Modifier.height(10.dp)) }
        items(shown, key = { "file-${it.id}" }) { file ->
            val sort = sortOf(file)
            Row(
                Modifier
                    .fillMaxWidth()
                    .heightIn(min = 64.dp)
                    .clip(RoundedCornerShape(18.dp))
                    .clickable(role = Role.Button) { opened = file.id }
                    .padding(start = 12.dp),
                Arrangement.spacedBy(12.dp),
                Alignment.CenterVertically,
            ) {
                Tile(sort.icon, sort.tone)
                Column(Modifier.weight(1f)) {
                    Say(titleOf(file.name), weight = FontWeight.SemiBold, lines = 2)
                    Say(lineOf(state, file), size = LetterSizes.s13, color = colors.muted, lines = 2)
                }
                if (folders.any { it.id != file.folder } || file.folder != null) {
                    IconButton(Icons.ellipsis, pages.shelf_fileOptions(titleOf(file.name)), { moving = file }, size = 44.dp)
                }
                file.agentId?.let { id ->
                    val bot = state.agent(id)
                    BotFace(bot.shape, colors.named(bot.color), Modifier.padding(end = 12.dp), size = 28.dp)
                }
            }
        }
    }
    elsewhere?.let { place ->
        Sheet(pages.shelf_linkTitle(place), { elsewhere = null }) {
            Say(pages.shelf_linkMissing(place), color = colors.muted)
            Submit(pages.shelf_close, { elsewhere = null })
        }
    }
    val file = (all?.files.orEmpty() + found?.files.orEmpty()).find { it.id == opened }
    if (file != null) FileSheet(activity, state, file) { opened = null }
    if (creating) {
        NameSheet(pages.shelf_newFolder, "", { creating = false }) {
            val id = newId()
            send(PageCommands.putFileFolder(id, it, folder?.id))
            folderId = id
        }
    }
    naming?.let { one ->
        NameSheet(pages.shelf_renameFolder, one.name, { naming = null }) { send(PageCommands.putFileFolder(one.id, it, one.parent)) }
    }
    options?.let { one ->
        val choices =
            listOf(
                Choice(pages.shelf_renameFolder, Icons.pencil) { naming = one },
                Choice(pages.shelf_removeFolder, Icons.trash, danger = true) { send(PageCommands.removeFileFolder(one.id)) },
            )
        Menu(one.name, choices, { options = null })
    }
    moving?.let { one ->
        val choices =
            folders.filter { it.id != one.folder }.map { to ->
                Choice(pages.shelf_moveTo(to.name), Icons.folder) { send(PageCommands.moveFile(one.id, to.id)) }
            } + listOfNotNull(one.folder?.let { Choice(pages.shelf_takeOut, Icons.x) { send(PageCommands.moveFile(one.id, null)) } })
        Menu(titleOf(one.name), choices, { moving = null })
    }
}

@Composable
private fun FolderLine(
    name: String,
    count: Int,
    on: Boolean,
    depth: Int,
    choose: () -> Unit,
    more: @Composable () -> Unit = {},
) {
    val colors = LocalColors.current
    val shape = RoundedCornerShape(16.dp)
    Row(
        Modifier
            .fillMaxWidth()
            .then(if (on) Modifier.shadow(1.dp, shape).background(colors.card, shape) else Modifier)
            .padding(end = 12.dp),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        Row(
            Modifier
                .weight(1f)
                .heightIn(min = 48.dp)
                .clickable(role = Role.Tab, onClick = choose)
                .padding(start = (12 + depth * INDENT).dp, end = 8.dp),
            Arrangement.spacedBy(12.dp),
            Alignment.CenterVertically,
        ) {
            Icon(Icons.folder, if (on) colors.ink else colors.muted, size = 19.dp)
            Say(name, Modifier.weight(1f), LetterSizes.s16, weight = if (on) FontWeight.SemiBold else FontWeight.Medium, lines = 2)
        }
        more()
        Say(count.toString(), size = LetterSizes.s13, color = colors.muted)
    }
}

/** A place outside to link, which says what is missing for it. */
@Composable
internal fun ElsewhereLine(
    known: String,
    place: String,
    link: String,
    choose: () -> Unit,
) {
    val colors = LocalColors.current
    Row(
        Modifier
            .fillMaxWidth()
            .heightIn(min = 48.dp)
            .clickable(role = Role.Button, onClick = choose)
            .padding(horizontal = 12.dp),
        Arrangement.spacedBy(12.dp),
        Alignment.CenterVertically,
    ) {
        BrandMark(brandOf(known), 24.dp) { Icon(Icons.folder, colors.muted, size = 19.dp) }
        Say(place, Modifier.weight(1f), LetterSizes.s16, weight = FontWeight.Medium, lines = 2)
        Say(link, size = LetterSizes.s13, color = colors.muted)
    }
}

/** One file: opening it, and the versions of a sheet or of a text. */
@Composable
private fun FileSheet(
    activity: MainActivity,
    state: TeamState,
    file: FileEntry,
    onClose: () -> Unit,
) {
    val w = LocalWords.current
    val pages = pageWords()
    val colors = LocalColors.current
    val sort = sortOf(file).name
    val versioned = sort == "sheet" || sort == "text"
    val asked = PageQuestions.fileChanges(file.id)
    var versions by rememberSaveable { mutableStateOf(false) }
    LaunchedEffect(versions, state.workspace?.filesRev) {
        if (versions) activity.graph.tell { read(asked) }
    }
    val history = state.readAs(asked.name, ListSerializer(ShelfChange.serializer()))
    val path = "${if (file.conversationId != null) "/files" else "/documents"}/${file.id}"

    fun who(change: ShelfChange) = authorName(state, pages, change.person, change.agent)

    fun send(command: Command) = activity.graph.tell { write(command) }

    Sheet(titleOf(file.name), onClose) {
        Say(lineOf(state, file), size = LetterSizes.s13, color = colors.muted)
        Say("${file.name}, ${w.fileSize(file.bytes)}")
        Button(pages.shelf_download, { openKept(activity, path, file.name) }, Modifier.fillMaxWidth(), Look.Strong)
        if (versioned) Button(pages.shelf_versions, { versions = true }, Modifier.fillMaxWidth())
        if (!versions || history == null) return@Sheet
        if (history.isEmpty()) Say(pages.shelf_noVersions, color = colors.muted)
        history.forEachIndexed { at, change ->
            Row(Modifier.fillMaxWidth(), Arrangement.spacedBy(12.dp), Alignment.CenterVertically) {
                val cell = change.cell
                Column(Modifier.weight(1f)) {
                    Say(if (cell != null) "$cell: ${pages.shelf_was(change.before, change.after)}" else who(change), lines = 2)
                    val by = if (cell != null) "${who(change)}, " else ""
                    Say("$by${dayWord(w, pages, change.at)}, ${timeOf(change.at)}", size = LetterSizes.s13, color = colors.muted)
                }
                if (cell == null && state.participates && at > 0) {
                    Button(pages.shelf_backTo, { send(PageCommands.restoreText(file.id, change.seq)) }, height = 44.dp)
                }
            }
        }
        if (state.participates && history.isNotEmpty()) {
            if (sort == "sheet") {
                Button(pages.shelf_undo, { send(PageCommands.undoCell(file.id, w.language.startsWith("pt"))) })
            } else {
                Button(pages.shelf_asItArrived, { send(PageCommands.restoreText(file.id, 0)) }, look = Look.Quiet)
            }
        }
    }
}
