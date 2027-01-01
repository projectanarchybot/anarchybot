// A conversation about to begin: what to ask, with whom, where to keep it and what goes attached
// (web/src/NewConversation.svelte).
package anarchy.app.screens

import anarchy.app.MainActivity
import anarchy.app.graph
import anarchy.app.ui.Button
import anarchy.app.ui.Choice
import anarchy.app.ui.Field
import anarchy.app.ui.Header
import anarchy.app.ui.IconButton
import anarchy.app.ui.Look
import anarchy.app.ui.Menu
import anarchy.app.ui.Option
import anarchy.app.ui.Say
import anarchy.app.ui.Sheet
import anarchy.app.ui.Submit
import anarchy.shared.generated.Art
import anarchy.shared.generated.Icons
import anarchy.shared.generated.LetterSizes
import anarchy.shared.look.BotFace
import anarchy.shared.look.Icon
import anarchy.shared.look.LocalColors
import anarchy.shared.look.LocalWords
import anarchy.shared.look.named
import anarchy.shared.state.TeamState
import anarchy.shared.state.newId
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.FlowRow
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.verticalScroll
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.platform.testTag
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.unit.dp
import okhttp3.RequestBody

@Composable
fun NewTalkScreen(
    activity: MainActivity,
    state: TeamState,
    way: Way,
    place: Place.New,
) {
    val w = LocalWords.current
    val colors = LocalColors.current
    val bots = state.bots
    var text by rememberSaveable { mutableStateOf(place.draft) }
    var picked by rememberSaveable { mutableStateOf<List<String>?>(null) }
    var folderId by rememberSaveable { mutableStateOf("") }
    var sheet by rememberSaveable { mutableStateOf("") }
    var files by remember { mutableStateOf(emptyList<Pair<String, RequestBody>>()) }
    // As the web: who was in the latest conversation, or else the first bot of the person.
    val latest =
        state.workspace
            ?.conversations
            ?.firstOrNull()
            ?.agentIds
            .orEmpty()
            .filter { id -> bots.any { it.id == id } }
    val team = (picked ?: latest.ifEmpty { bots.take(1).map { it.id } }).filter { id -> bots.any { it.id == id } }
    val folders = state.workspace?.folders.orEmpty()

    Header(w.newConversation, way::back)
    Column(
        Modifier.fillMaxSize().verticalScroll(rememberScrollState()).padding(horizontal = 16.dp),
        Arrangement.spacedBy(14.dp),
    ) {
        Field(text, { text = it }, w.emptyPlaceholder, Modifier.testTag("newText"), lines = 6)
        val groups = state.workspace?.groups.orEmpty()
        if (groups.isNotEmpty()) {
            FlowRow(horizontalArrangement = Arrangement.spacedBy(8.dp), verticalArrangement = Arrangement.spacedBy(8.dp)) {
                groups.forEach { group ->
                    val on = group.agentIds.toSet() == team.toSet()
                    Button(group.name, { picked = group.agentIds }, look = if (on) Look.Strong else Look.Outline, height = 44.dp)
                }
            }
        }
        FormRow(Icons.users, w.agents) {
            team.forEach { id ->
                val bot = state.agent(id)
                Box(
                    Modifier
                        .size(48.dp)
                        .clip(RoundedCornerShape(14.dp))
                        .clickable(role = Role.Button) { picked = team - id }
                        .semantics { contentDescription = w.takeOut(bot.name) },
                    Alignment.Center,
                ) { BotFace(bot.shape, colors.named(bot.color), size = 40.dp) }
            }
            if (bots.isEmpty()) {
                Button(w.createBot, { way.go(Place.NewBot) }, height = 44.dp)
            } else {
                IconButton(Icons.plus, w.addAgent, { sheet = "bots" }, ring = colors.line)
            }
        }
        if (folders.isNotEmpty()) {
            FormRow(Icons.folderPlus, w.folders_keepIn) {
                Button(folders.find { it.id == folderId }?.name ?: w.folders_none, { sheet = "folder" }, height = 44.dp)
            }
        }
        FormRow(Icons.paperclip, w.attachments) {
            files.forEachIndexed { at, (name, _) ->
                Button("$name ×", { files = files.filterIndexed { other, _ -> other != at } }, height = 44.dp)
            }
            Button(w.choose, { sheet = "files" }, Modifier.testTag("chooseFiles"), height = 44.dp)
        }
        if (sheet == "files") AttachMenu(activity, { files = files + it }) { sheet = "" }
        Submit(
            w.start,
            {
                val id = newId()
                val asked = text.trim()
                val folder = folderId.ifEmpty { null }
                val sent = files
                activity.graph.tell { create(team, asked, id, folder, sent) }
                way.replace(Place.Chat(id))
            },
            Modifier.testTag("start").padding(bottom = 16.dp),
            enabled = text.isNotBlank() && team.isNotEmpty(),
        )
    }

    when (sheet) {
        "bots" -> {
            val others =
                bots.filterNot { it.id in team }.map { bot -> Choice(bot.name) { picked = team + bot.id } }
            Menu(w.addAgent, others + Choice("${w.createBot}…", Icons.plus) { way.go(Place.NewBot) }, { sheet = "" })
        }
        "folder" ->
            Sheet(w.folders_keepIn, { sheet = "" }) {
                Option(w.folders_none, folderId.isEmpty(), {
                    folderId = ""
                    sheet = ""
                })
                folders.forEach { folder ->
                    Option(folder.name, folderId == folder.id, {
                        folderId = folder.id
                        sheet = ""
                    })
                }
            }
    }
}

/** A row of the form: what it is on the left, what was chosen beside it. */
@Composable
private fun FormRow(
    art: Art,
    label: String,
    content: @Composable () -> Unit,
) {
    val colors = LocalColors.current
    Row(Modifier.fillMaxWidth().heightIn(min = 52.dp), Arrangement.spacedBy(8.dp), Alignment.CenterVertically) {
        Row(Modifier.width(104.dp), Arrangement.spacedBy(8.dp), Alignment.CenterVertically) {
            Icon(art, colors.muted)
            Say(label, size = LetterSizes.s14, color = colors.muted, lines = 2)
        }
        FlowRow(Modifier.weight(1f), Arrangement.spacedBy(8.dp), Arrangement.spacedBy(8.dp)) { content() }
    }
}
