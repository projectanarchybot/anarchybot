// What a bot does without asking and how far it goes (web/src/agents/TrustCards.svelte and
// SpendingTools.svelte). Each choice is kept at once: it is not of the profile.
package anarchy.app.screens

import anarchy.app.MainActivity
import anarchy.app.graph
import anarchy.app.ui.Button
import anarchy.app.ui.Card
import anarchy.app.ui.Field
import anarchy.app.ui.Look
import anarchy.app.ui.Say
import anarchy.app.ui.Segmented
import anarchy.app.ui.Switch
import anarchy.app.ui.Title
import anarchy.shared.contract.AppTool
import anarchy.shared.contract.BotPageCommands
import anarchy.shared.contract.Commands
import anarchy.shared.contract.Connector
import anarchy.shared.contract.PayAlone
import anarchy.shared.contract.ServerSettings
import anarchy.shared.contract.Trust
import anarchy.shared.generated.Art
import anarchy.shared.generated.Icons
import anarchy.shared.generated.LetterSizes
import anarchy.shared.glance.money
import anarchy.shared.look.Icon
import anarchy.shared.look.LocalColors
import anarchy.shared.look.LocalWords
import anarchy.shared.look.pageWords
import anarchy.shared.state.PageQuestions
import anarchy.shared.state.TeamState
import anarchy.shared.things.Money
import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.runtime.Composable
import androidx.compose.runtime.DisposableEffect
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberUpdatedState
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.focus.onFocusChanged
import androidx.compose.ui.platform.testTag
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import kotlinx.serialization.builtins.ListSerializer

/** A card with a drawing beside its title, as those of the page of a bot. */
@Composable
internal fun TitledCard(
    art: Art,
    tone: String,
    title: String,
    after: @Composable () -> Unit = {},
    content: @Composable () -> Unit,
) = Card(radius = 24.dp, padding = 20.dp) {
    Row(Modifier.fillMaxWidth(), Arrangement.spacedBy(12.dp), Alignment.CenterVertically) {
        Tile(art, tone)
        Title(title, Modifier.weight(1f), LetterSizes.s16)
        after()
    }
    content()
}

private class Area(
    val key: String,
    val art: Art,
    val tone: String,
    val name: String,
    val help: String,
)

/** How it goes where nothing was chosen, as its level has it. */
private fun usual(
    autonomy: String,
    area: String,
): String =
    when {
        autonomy == "read" -> "looks"
        autonomy == "careful" -> "prepares"
        area == "files" || (area == "messages" && autonomy == "act") -> "does"
        else -> "prepares"
    }

/** How paying stands for this bot: with the person, or by itself up to what they set. */
@Composable
private fun paying(
    activity: MainActivity,
    state: TeamState,
    id: String,
): String {
    val pages = pageWords()
    val words = LocalWords.current
    val told = remember(id) { Answer<PayAlone>() }
    // Another revision: something of the bot was changed somewhere else.
    LaunchedEffect(id, state.workspace?.agents) {
        told.ask(activity, words, Commands.payAlone(id), "payAlone", PayAlone.serializer())
    }
    val choice = told.value?.choice ?: return pages.trust_pay

    fun amount(cents: Long) = words.money(Money(cents, choice.currency))
    return pages.payAlone_upTo(amount(choice.eachLimit), amount(choice.dayLimit))
}

@Composable
internal fun TrustCards(
    activity: MainActivity,
    state: TeamState,
    id: String,
    autonomy: String,
    /** The connected apps the bot uses. */
    connectors: List<String>,
    /** Whether it opens pages at all. */
    browses: Boolean,
) {
    val pages = pageWords()
    val colors = LocalColors.current
    LaunchedEffect(id) {
        activity.graph.tell {
            read(PageQuestions.trust(id))
            read(PageQuestions.settings)
        }
    }
    val told = state.readAs("trust:$id", Trust.serializer())
    val sent = rememberSent(told)
    val trust = sent.value(told) ?: return
    var failure by rememberSaveable { mutableStateOf("") }

    fun save(next: Trust) {
        failure = ""
        // Read again: the server writes each site its own way.
        sent.send(activity, next, BotPageCommands.setTrust(id, next), { failure = it }) {
            activity.graph.tell { read(PageQuestions.trust(id)) }
        }
    }
    val areas =
        listOf(
            Area("calendar", Icons.calendar, "red", pages.trust_areas_calendar, pages.trust_areaHelp_calendar),
            Area("mail", Icons.mail, "blue", pages.trust_areas_mail, pages.trust_areaHelp_mail),
            Area("messages", Icons.messageCircle, "green", pages.trust_areas_messages, pages.trust_areaHelp_messages),
            Area("purchases", Icons.shoppingBasket, "orange", pages.trust_areas_purchases, pages.trust_areaHelp_purchases),
            Area("files", Icons.fileText, "violet", pages.trust_areas_files, pages.trust_areaHelp_files),
        )
    val levels =
        listOf("looks" to pages.trust_levels_looks, "prepares" to pages.trust_levels_prepares, "does" to pages.trust_levels_does)
    TitledCard(Icons.shield, "blue", pages.trust_title) {
        Say(pages.trust_note, size = LetterSizes.s13, color = colors.muted)
        Failure(failure)
        areas.forEach { area ->
            Column(verticalArrangement = Arrangement.spacedBy(10.dp)) {
                Row(horizontalArrangement = Arrangement.spacedBy(12.dp), verticalAlignment = Alignment.CenterVertically) {
                    Tile(area.art, area.tone)
                    Column(Modifier.weight(1f)) {
                        Say(area.name, weight = FontWeight.SemiBold)
                        Say(area.help, size = LetterSizes.s13, color = colors.muted)
                    }
                }
                Segmented(area.name, levels, trust.areas[area.key] ?: usual(autonomy, area.key), {
                    save(trust.copy(areas = trust.areas + (area.key to it)))
                }, Modifier.testTag("trust-${area.key}"))
            }
        }
        Box(Modifier.fillMaxWidth().height(1.dp).background(colors.line))
        Row(horizontalArrangement = Arrangement.spacedBy(10.dp), verticalAlignment = Alignment.CenterVertically) {
            Icon(Icons.hand, colors.muted, size = 18.dp)
            Say(paying(activity, state, id), Modifier.weight(1f), LetterSizes.s13, colors.muted)
        }
        // Only a bot that asks sometimes or goes ahead is let do anything alone.
        if (autonomy != "ask" && autonomy != "act") Say(pages.trust_stillAsks, size = LetterSizes.s13, color = colors.muted)
    }
    val settings = state.readAs("settings", ServerSettings.serializer())
    val used = settings?.connectors.orEmpty().filter { it.id in connectors }
    if (browses || used.isNotEmpty()) Reach(activity, id, trust, used, browses, ::save)
}

@Composable
private fun Reach(
    activity: MainActivity,
    id: String,
    trust: Trust,
    used: List<Connector>,
    browses: Boolean,
    save: (Trust) -> Unit,
) {
    val pages = pageWords()
    val colors = LocalColors.current
    Card(radius = 24.dp, padding = 20.dp) {
        Title(pages.trust_reachTitle, size = LetterSizes.s16)
        if (browses) Sites(trust, save)
        val reaches = listOf("reads" to pages.trust_reach_reads, "changes" to pages.trust_reach_changes, "all" to pages.trust_reach_all)
        used.forEach { app ->
            Say(app.name, weight = FontWeight.Medium)
            Segmented(app.name, reaches, trust.apps[app.id] ?: "all", { save(trust.copy(apps = trust.apps + (app.id to it))) })
            Spending(activity, id, app.id, trust.spends?.get(app.id).orEmpty()) { tool, on ->
                val marked = trust.spends?.get(app.id).orEmpty() + (tool to on)
                save(trust.copy(spends = trust.spends.orEmpty() + (app.id to marked)))
            }
        }
        if (used.isNotEmpty()) Say(pages.trust_reachHelp, size = LetterSizes.s13, color = colors.muted)
    }
}

/** The only sites it may open, one to a line: sent when the person leaves the field. */
@Composable
private fun Sites(
    trust: Trust,
    save: (Trust) -> Unit,
) {
    val pages = pageWords()
    var typed by rememberSaveable { mutableStateOf<String?>(null) }

    fun send() {
        val written = typed ?: return
        typed = null
        val sites = written.split(Regex("""[\s,]+""")).filter { it.isNotEmpty() }
        save(trust.copy(sites = sites.ifEmpty { null }))
    }
    val last by rememberUpdatedState(::send)
    DisposableEffect(Unit) { onDispose { last() } }
    Say(pages.trust_sites, weight = FontWeight.Medium)
    var focused by remember { mutableStateOf(false) }
    Field(
        typed ?: trust.sites?.joinToString("\n").orEmpty(),
        { typed = it },
        pages.trust_sites,
        Modifier.testTag("trustSites").onFocusChanged {
            if (focused && !it.isFocused) send()
            focused = it.isFocused
        },
        lines = 4,
        boxed = true,
    )
    Say(pages.trust_sitesHelp, size = LetterSizes.s13, color = LocalColors.current.muted)
}

/** Which tools of one app spend credits: asked before each use, below the level that goes ahead. */
@Composable
private fun Spending(
    activity: MainActivity,
    id: String,
    connector: String,
    /** What the person marked; the rest is as the app and the name of the tool say. */
    marked: Map<String, Boolean>,
    mark: (String, Boolean) -> Unit,
) {
    val pages = pageWords()
    val words = LocalWords.current
    var open by rememberSaveable { mutableStateOf(false) }
    val asked = remember { Answer<List<AppTool>>() }
    LaunchedEffect(open) {
        if (open) asked.ask(activity, words, BotPageCommands.appTools(id, connector), "appTools", ListSerializer(AppTool.serializer()))
    }
    Button(pages.trust_spending, { open = !open }, look = Look.Quiet, height = 44.dp)
    if (!open) return
    Failure(asked.failure)
    val none = asked.value?.isEmpty() == true
    Say(if (none) pages.trust_noTools else pages.trust_spendingHelp, size = LetterSizes.s13, color = LocalColors.current.muted)
    asked.value?.forEach { tool -> Switch(tool.name, marked[tool.name] ?: tool.spends) { mark(tool.name, it) } }
}
