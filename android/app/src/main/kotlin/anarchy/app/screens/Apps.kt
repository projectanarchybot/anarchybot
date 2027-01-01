// The apps of the person, as the web shows them on a phone (web/src/apps): the ones this program has,
// with the search, the arranging of the menu and the way to the settings.
package anarchy.app.screens

import anarchy.app.MainActivity
import anarchy.app.graph
import anarchy.app.ui.Button
import anarchy.app.ui.Count
import anarchy.app.ui.Field
import anarchy.app.ui.IconButton
import anarchy.app.ui.Look
import anarchy.app.ui.Say
import anarchy.app.ui.Title
import anarchy.shared.contract.Commands
import anarchy.shared.contract.PageCommands
import anarchy.shared.generated.AppLooks
import anarchy.shared.generated.Icons
import anarchy.shared.generated.LetterSizes
import anarchy.shared.look.BotFace
import anarchy.shared.look.Icon
import anarchy.shared.look.LocalColors
import anarchy.shared.look.LocalWords
import anarchy.shared.look.named
import anarchy.shared.look.pageWords
import anarchy.shared.state.Questions
import anarchy.shared.state.TeamState
import anarchy.shared.state.appsFor
import anarchy.shared.state.inBar
import anarchy.shared.state.menuOf
import anarchy.shared.state.placeInMenu
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.BoxWithConstraints
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.FlowRow
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.verticalScroll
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
import androidx.compose.ui.platform.testTag
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.semantics.stateDescription
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp

private const val SMALL_PER_LINE = 4

/** The apps this program has, and where each one leads. */
private val OPENS: Map<String, (Way) -> Unit> =
    mapOf(
        "conversas" to { way -> way.tab(Place.Chats) },
        "quadro" to { way -> way.tab(Place.Board) },
        "agenda" to { way -> way.go(Place.Agenda) },
        "dinheiro" to { way -> way.go(Place.Page("dinheiro")) },
        "listas" to { way -> way.go(Place.Page("listas")) },
        "saude" to { way -> way.go(Place.Page("saude")) },
        "sobre" to { way -> way.go(Place.Page("sobre")) },
        "arquivos" to { way -> way.go(Place.Page("arquivos")) },
        "email" to { way -> way.go(Place.Page("email")) },
        "rotinas" to { way -> way.go(Place.Page("rotinas")) },
        "automacoes" to { way -> way.go(Place.Page("automacoes")) },
        "fluxos" to { way -> way.go(Place.Page("fluxos")) },
        "agentes" to { way -> way.go(Place.Page("agentes")) },
        "uso" to { way -> way.go(Place.Page("uso")) },
        "prontos" to { way -> way.go(Place.Page("prontos")) },
    )

@Composable
fun AppsScreen(
    activity: MainActivity,
    state: TeamState,
    way: Way,
) {
    val w = LocalWords.current
    val pages = pageWords()
    val colors = LocalColors.current
    val waiting = state.workspace?.requests?.size ?: 0
    LaunchedEffect(state.workspace?.itemsRev) { activity.graph.tell { read(Questions.cards("waiting")) } }
    val cards = remember(state.read, state.writes) { state.things("cards:waiting").count { it.stage == "waiting" } }
    var query by rememberSaveable { mutableStateOf("") }
    var arranging by rememberSaveable { mutableStateOf(false) }

    val chosen = state.arranged.apps
    val shown = inBar(state.advanced, chosen).toSet()
    val wanted = query.trim().lowercase()
    val listed =
        appsFor(state.advanced)
            .filter { it in OPENS }
            .filter {
                w.apps[it]
                    .orEmpty()
                    .lowercase()
                    .contains(wanted)
            }
    val sections =
        listOf(
            Triple(w.appsPage_work, "", listed.filter { AppLooks.getValue(it).group == "work" || it == "conversas" }),
            Triple(w.appsPage_life, "", listed.filter { AppLooks.getValue(it).group == "life" }),
            Triple(pages.appsPage_more, pages.appsPage_moreNote, listed.filter { AppLooks.getValue(it).group == "more" }),
        ).filter { it.third.isNotEmpty() }

    fun move(
        key: String,
        into: Boolean,
    ) = activity.graph.tell {
        // The menu is moved on the server, which has to hold it first.
        if (this.state.value.arranged.apps
                .isEmpty()
        ) {
            write(PageCommands.startMenu(menuOf(emptyList())))
        }
        write(Commands.arrange("app", key, into, placeInMenu(key, this.state.value.arranged.apps)))
    }

    Column(Modifier.fillMaxWidth()) {
        Column(Modifier.weight(1f).verticalScroll(rememberScrollState()).padding(horizontal = 16.dp), Arrangement.spacedBy(14.dp)) {
            Row(Modifier.fillMaxWidth().padding(top = 8.dp), verticalAlignment = Alignment.CenterVertically) {
                Title(w.apps["apps"].orEmpty(), Modifier.weight(1f))
                Button(
                    if (arranging) pages.appsPage_arranged else pages.appsPage_arrange,
                    { arranging = !arranging },
                    Modifier.testTag("arrangeApps"),
                    Look.Quiet,
                    44.dp,
                )
                IconButton(Icons.settings, w.settings, { way.go(Place.Settings()) })
            }
            Field(query, { query = it }, w.appsPage_search, Modifier.testTag("searchApps"), leading = Icons.search)
            sections.forEach { (title, note, apps) ->
                Column(Modifier.fillMaxWidth(), Arrangement.spacedBy(12.dp)) {
                    Say(title, size = LetterSizes.s16, weight = FontWeight.SemiBold)
                    if (note.isNotEmpty()) Say(note, color = colors.muted)
                    BoxWithConstraints(Modifier.fillMaxWidth()) {
                        val gap = 12.dp
                        val small = (maxWidth - gap * (SMALL_PER_LINE - 1)) / SMALL_PER_LINE
                        val big = (maxWidth - gap) / 2
                        FlowRow(Modifier.fillMaxWidth(), Arrangement.spacedBy(gap), Arrangement.spacedBy(gap)) {
                            apps.forEach { key ->
                                // An app of those hidden on the menu offers to be put in it.
                                val card = arranging || (AppLooks.getValue(key).group == "more" && key !in shown)
                                if (card) {
                                    AppCard(key, key in shown, big, { OPENS.getValue(key)(way) }) { move(key, it) }
                                } else {
                                    App(
                                        key,
                                        small,
                                        if (key == "conversas") {
                                            waiting
                                        } else if (key == "quadro") {
                                            cards
                                        } else {
                                            0
                                        },
                                    ) {
                                        OPENS.getValue(key)(way)
                                    }
                                }
                            }
                        }
                    }
                }
            }
            val main = state.assistantId?.let(state::agent)
            if (main != null && state.participates) {
                Row(
                    Modifier
                        .fillMaxWidth()
                        .clip(RoundedCornerShape(22.dp))
                        .background(colors.card)
                        .border(1.dp, colors.line, RoundedCornerShape(22.dp))
                        .clickable(role = Role.Button) { way.tab(Place.Home) }
                        .padding(14.dp),
                    Arrangement.spacedBy(12.dp),
                    Alignment.CenterVertically,
                ) {
                    BotFace(main.shape, colors.named(main.color), size = 44.dp, state = "listening")
                    Say(w.appsPage_tip, Modifier.weight(1f))
                }
            }
        }
        Tabs(way, waiting)
    }
}

/** One app: its drawing, its name and, at the corner, how much in it waits for the person. */
@Composable
private fun App(
    key: String,
    width: Dp,
    waiting: Int,
    open: () -> Unit,
) {
    val w = LocalWords.current
    val colors = LocalColors.current
    val look = AppLooks.getValue(key)
    Box(
        Modifier
            .width(width)
            .clip(RoundedCornerShape(14.dp))
            .clickable(role = Role.Button, onClick = open)
            .semantics { if (waiting > 0) stateDescription = "$waiting ${w.waitingForYou}" }
            .padding(vertical = 6.dp),
    ) {
        Column(Modifier.fillMaxWidth(), Arrangement.spacedBy(8.dp), Alignment.CenterHorizontally) {
            Icon(look.icon, colors.named(look.color), size = 64.dp, lit = true)
            Say(w.apps[key].orEmpty(), size = LetterSizes.s13, weight = FontWeight.SemiBold, align = TextAlign.Center, lines = 2)
        }
        if (waiting > 0) Count(waiting, Modifier.align(Alignment.TopEnd))
    }
}

/** The card of an app while the menu is arranged: what it is for, and the way in or out of the menu. */
@Composable
private fun AppCard(
    key: String,
    inMenu: Boolean,
    width: Dp,
    open: () -> Unit,
    move: (Boolean) -> Unit,
) {
    val w = LocalWords.current
    val pages = pageWords()
    val colors = LocalColors.current
    val look = AppLooks.getValue(key)
    val name = w.apps[key].orEmpty()
    val shape = RoundedCornerShape(26.dp)
    Column(
        Modifier
            .width(width)
            .clip(shape)
            .background(colors.card)
            .border(1.dp, colors.line, shape)
            .clickable(role = Role.Button, onClick = open)
            .padding(18.dp),
        Arrangement.spacedBy(12.dp),
    ) {
        Icon(look.icon, colors.named(look.color), size = 52.dp, lit = true)
        Say(name, size = LetterSizes.s16, weight = FontWeight.SemiBold)
        Say(w.appNotes[key].orEmpty(), size = LetterSizes.s13, color = colors.muted)
        val said = if (inMenu) pages.appsPage_takeOutNamed(name) else pages.appsPage_putNamed(name)
        Button(
            if (inMenu) pages.appsPage_takeOut else pages.appsPage_put,
            { move(!inMenu) },
            Modifier.fillMaxWidth().semantics { contentDescription = said },
            height = 44.dp,
        )
    }
}
