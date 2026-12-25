// What one bot already made, the pinned ones first (web/src/live-pages/Made.svelte).
package anarchy.app.screens

import anarchy.app.MainActivity
import anarchy.app.graph
import anarchy.app.ui.IconButton
import anarchy.app.ui.Say
import anarchy.app.ui.Segmented
import anarchy.app.ui.whenOf
import anarchy.shared.contract.Commands
import anarchy.shared.contract.Made
import anarchy.shared.generated.Icons
import anarchy.shared.generated.LetterSizes
import anarchy.shared.look.LocalColors
import anarchy.shared.look.pageWords
import anarchy.shared.state.PageQuestions
import anarchy.shared.state.TeamState
import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import kotlinx.serialization.builtins.ListSerializer

@Composable
internal fun MadeList(
    activity: MainActivity,
    state: TeamState,
    way: Way,
    id: String,
) {
    val pages = pageWords()
    val colors = LocalColors.current
    LaunchedEffect(id, state.workspace?.pagesRev) { activity.graph.tell { read(PageQuestions.madeBy(id)) } }
    val made = state.readAs("madeBy:$id", ListSerializer(Made.serializer()))
    var kind by rememberSaveable { mutableStateOf("all") }
    val pinned = state.arranged.made.toSet()
    val kinds =
        listOf(
            "all" to pages.livePages_made_all,
            "page" to pages.livePages_made_page,
            "text" to pages.livePages_made_text,
            "photo" to pages.livePages_made_photo,
        )
    Segmented(pages.livePages_made_label, kinds, kind, { kind = it })
    val list = made.orEmpty().filter { kind == "all" || it.kind == kind }.sortedByDescending { it.id in pinned }
    if (made != null && list.isEmpty()) Say(pages.livePages_nothingMade, color = colors.muted)
    list.forEach { one ->
        val kept = one.id in pinned
        Row(
            Modifier
                .fillMaxWidth()
                .heightIn(min = 64.dp)
                .background(colors.field, RoundedCornerShape(18.dp))
                .padding(start = 12.dp, end = 8.dp),
            Arrangement.spacedBy(12.dp),
            Alignment.CenterVertically,
        ) {
            Row(
                Modifier
                    .weight(1f)
                    .clip(RoundedCornerShape(14.dp))
                    .clickable(role = Role.Button) {
                        val conversation = one.conversationId
                        // A live page is the server's own: it opens in the browser of the phone.
                        if (one.kind == "page") {
                            val server = activity.graph.session?.server
                            server?.let { open(activity, "${it.origin}/#/paginas/${one.id}") }
                        } else if (conversation != null) {
                            way.go(Place.Chat(conversation))
                        }
                    }.padding(vertical = 8.dp),
                Arrangement.spacedBy(12.dp),
                Alignment.CenterVertically,
            ) {
                when (one.kind) {
                    "photo" -> Tile(Icons.image, "green")
                    "text" -> Tile(Icons.fileText, "yellow")
                    else -> Tile(Icons.globe, "blue")
                }
                val label =
                    when (one.kind) {
                        "page" -> pages.livePages_kinds_page
                        "text" -> pages.livePages_kinds_text
                        else -> pages.livePages_kinds_photo
                    }
                Column(Modifier.weight(1f)) {
                    Say(one.title, weight = FontWeight.SemiBold, lines = 1)
                    Say("$label, ${whenOf(one.at)}", size = LetterSizes.s13, color = colors.muted, lines = 1)
                }
            }
            if (state.participates) {
                IconButton(
                    Icons.pin,
                    if (kept) pages.livePages_unpin(one.title) else pages.livePages_pin(one.title),
                    { activity.graph.tell { write(Commands.arrange("made", one.id, pinned = !kept)) } },
                    size = 44.dp,
                    ink = if (kept) colors.ink else colors.muted,
                )
            }
        }
    }
}
