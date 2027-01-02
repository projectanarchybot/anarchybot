// The settings: the way in, with each section and how it stands, the search, and the section that is
// open (web/src/settings/SettingsPage.svelte and SectionList.svelte).
package anarchy.app.screens

import anarchy.app.MainActivity
import anarchy.app.graph
import anarchy.app.notify.Alive
import anarchy.app.notify.Deliverer
import anarchy.app.ui.Button
import anarchy.app.ui.Card
import anarchy.app.ui.Count
import anarchy.app.ui.Field
import anarchy.app.ui.Header
import anarchy.app.ui.IconButton
import anarchy.app.ui.LinkRow
import anarchy.app.ui.Look
import anarchy.app.ui.Say
import anarchy.app.ui.writtenAt
import anarchy.shared.contract.CareCommands
import anarchy.shared.contract.General
import anarchy.shared.contract.Offering
import anarchy.shared.contract.ServerSettings
import anarchy.shared.contract.YouCommands
import anarchy.shared.generated.Art
import anarchy.shared.generated.Icons
import anarchy.shared.generated.LetterSizes
import anarchy.shared.look.Icon
import anarchy.shared.look.LocalColors
import anarchy.shared.look.LocalWords
import anarchy.shared.look.named
import anarchy.shared.look.pageWords
import anarchy.shared.state.PageQuestions
import anarchy.shared.state.TeamState
import anarchy.shared.things.SettingsCard
import anarchy.shared.things.SettingsSection
import anarchy.shared.things.dollars
import anarchy.shared.things.findSettings
import anarchy.shared.things.hasSection
import anarchy.shared.things.settingsReader
import anarchy.shared.things.webCards
import android.icu.text.ListFormatter
import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ColumnScope
import androidx.compose.foundation.layout.FlowRow
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.verticalScroll
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.key
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.testTag
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import java.util.Locale

/** The section of the help, which the web opens over the settings and has no card of its own. */
private const val HELP = "ajuda"

/** Where a section is opened: the people have a page of their own. */
fun settingsPlace(section: SettingsSection): Place =
    if (section == SettingsSection.PESSOAS) Place.Page("pessoas") else Place.Settings(section.key)

@Composable
fun SettingsScreen(
    activity: MainActivity,
    state: TeamState,
    way: Way,
    section: String,
    /** The bar of the app under it; beside the list of the sections only the list has it. */
    tabs: Boolean = true,
) {
    // Coming in again makes a new session, which is asked too.
    LaunchedEffect(activity.graph.session) { activity.graph.tell { read(PageQuestions.settings) } }
    val reader = state.settingsReader()
    val open = SettingsSection.entries.find { it.key == section && hasSection(reader, it) }
    val w = LocalWords.current
    val pages = pageWords()
    // What one section kept on the screen is not carried into the next.
    key(section) {
        val trial = remember { NoticeTrial() }
        when {
            section == HELP ->
                SettingsPage(activity, state, way, pages.helpDesk_title, "settingsHelp", tabs) { Help(activity) }
            open == null ->
                SettingsPage(activity, state, way, w.settings, "settingsEntry", tabs, {
                    IconButton(Icons.bookOpen, pages.helpDesk_title, { way.go(Place.Settings(HELP)) }, Modifier.testTag("help"), 44.dp)
                }) { Entry(activity, state, way) }
            else ->
                SettingsPage(activity, state, way, pages.settingsSections_names[open.key].orEmpty(), "settings-${open.key}", tabs, {
                    if (open == SettingsSection.AVISOS) TrialButton(activity, trial)
                }) { SectionBody(activity, state, open, trial) }
        }
    }
}

@Composable
private fun SettingsPage(
    activity: MainActivity,
    state: TeamState,
    way: Way,
    title: String,
    tag: String,
    tabs: Boolean,
    actions: @Composable () -> Unit = {},
    content: @Composable ColumnScope.() -> Unit,
) {
    val w = LocalWords.current
    Column(Modifier.fillMaxSize()) {
        Header(title, way::back, section = true, actions = actions)
        Column(
            Modifier
                .fillMaxWidth()
                .weight(1f)
                .verticalScroll(rememberScrollState())
                .padding(16.dp)
                .testTag(tag),
            Arrangement.spacedBy(14.dp),
        ) {
            Line(state) { activity.graph.tell { retryNow() } }
            Failure(state.denied?.let { w.refusal[it] ?: it }.orEmpty())
            content()
        }
        if (tabs) Tabs(way, state.workspace?.requests?.size ?: 0)
    }
}

/** The cards whose section depends on who looks. */
@Composable
private fun UpkeepSection(
    activity: MainActivity,
    state: TeamState,
    section: SettingsSection,
) {
    val reader = state.settingsReader()
    val here = { card: SettingsCard -> card.has(reader) && card.section(reader) == section }
    if (here(SettingsCard.REGISTRO)) EntriesCard(activity, state)
    if (here(SettingsCard.APERTO)) TightCard(activity, state)
    val pace = here(SettingsCard.RITMO)
    val running = here(SettingsCard.RODANDO)
    if (pace || running) PaceCards(activity, state, pace, running)
}

@Composable
private fun DataSection(
    activity: MainActivity,
    state: TeamState,
) {
    val reader = state.settingsReader()
    if (SettingsCard.DADOS.has(reader)) DataCard(activity)
    if (SettingsCard.SENHAS.has(reader)) PasswordsCard(activity, state)
    if (SettingsCard.NOTAS.has(reader)) NotesCard(activity)
    if (SettingsCard.COFRE.has(reader)) VaultCard(activity, state)
    // Who owns the server has the old conversations with it; for the others they are among their data.
    if (!state.owns && state.participates) LeavingCard(activity)
}

@Composable
private fun SectionBody(
    activity: MainActivity,
    state: TeamState,
    section: SettingsSection,
    trial: NoticeTrial,
) {
    val settings = state.readAs("settings", ServerSettings.serializer())
    when (section) {
        SettingsSection.PERFIL -> ProfileSection(activity, state)
        SettingsSection.APARENCIA -> LookSection(activity, state, settings)
        SettingsSection.AVISOS -> NoticesSection(activity, state, settings, trial)
        SettingsSection.SUGESTOES -> OfferingSection(activity, state)
        SettingsSection.PERMISSOES -> PermissionsSection(activity, state)
        SettingsSection.DISPOSITIVOS -> DevicesSection(activity, state, settings)
        SettingsSection.PROVEDORES -> ProvidersSection(activity, state, settings)
        SettingsSection.SERVIDOR -> ServerSection(activity, state, settings)
        SettingsSection.DADOS -> DataSection(activity, state)
        // Only the web has what is in this one, and the people are a page of their own.
        SettingsSection.BOTS, SettingsSection.PESSOAS -> {}
    }
    UpkeepSection(activity, state, section)
    WebRows(activity, state, section)
}

/** What of a section only the web has: each line opens the web there, and asks nothing technical. */
@Composable
private fun WebRows(
    activity: MainActivity,
    state: TeamState,
    section: SettingsSection,
) {
    val w = LocalWords.current
    val reader = state.settingsReader()
    val cards = webCards(reader, section)
    if (cards.isEmpty()) return
    val pages = pageWords()
    val origin =
        activity.graph.session
            ?.server
            ?.origin ?: return
    Card(padding = 12.dp, spacing = 4.dp) {
        cards.forEach { card ->
            LinkRow(
                pages.titleOf(card),
                w.app_opensOnWeb,
                { open(activity, "$origin/#/configuracoes/${card.address(reader)}") },
                Modifier.testTag("web-${card.key}"),
                outside = true,
            )
        }
    }
}

@Composable
private fun Entry(
    activity: MainActivity,
    state: TeamState,
    way: Way,
) {
    val w = LocalWords.current
    val pages = pageWords()
    val colors = LocalColors.current
    var query by rememberSaveable { mutableStateOf("") }
    Field(query, { query = it }, pages.finding_label, Modifier.testTag("searchSettings"), leading = Icons.search)
    if (query.isNotBlank()) {
        Results(state, way, query)
        return
    }
    val reader = state.settingsReader()
    val settings = state.readAs("settings", ServerSettings.serializer())
    // What only the server answers is said; until then the row tells what the section is about.
    val offering = remember { Answer<Offering>() }
    val general = remember { Answer<General>() }
    LaunchedEffect(reader.assistant) {
        if (reader.participates && reader.assistant) offering.ask(activity, w, YouCommands.offering(), "offering", Offering.serializer())
        if (reader.owns) general.ask(activity, w, CareCommands.general(), "general", General.serializer())
    }
    val listed = SettingsSection.entries.filter { hasSection(reader, it) }
    val server = state.workspace?.serverName
    listOf(
        pages.settingsSections_personal to listed.filterNot { it.server },
        pages.settingsSections_ofServer(server.orEmpty()) to listed.filter { it.server },
    ).filter { it.second.isNotEmpty() }.forEach { (title, sections) ->
        Column(verticalArrangement = Arrangement.spacedBy(6.dp)) {
            Heading(title)
            Card(padding = 12.dp, spacing = 4.dp) {
                sections.forEach { section ->
                    val fresh = section == SettingsSection.SERVIDOR && general.value?.program?.newer != null
                    val broken =
                        settings?.connectors?.count { it.error != null }.takeIf {
                            section == SettingsSection.PROVEDORES && reader.advanced
                        } ?: 0
                    LinkRow(
                        pages.settingsSections_names[section.key].orEmpty(),
                        noteOf(activity, state, settings, offering.value, section),
                        { way.go(settingsPlace(section)) },
                        Modifier.testTag(if (section == SettingsSection.PESSOAS) "people" else "section-${section.key}"),
                        lead = { SectionLead(state, section) },
                        tail = {
                            if (fresh) Dot(pages.settingsSections_newVersion)
                            if (broken > 0) Count(broken, ink = colors.panel)
                        },
                    )
                }
            }
        }
    }
}

/** As the web on a phone: what is new is a dot, said by its word. */
@Composable
private fun Dot(said: String) =
    Box(
        Modifier
            .size(10.dp)
            .background(LocalColors.current.orange, CircleShape)
            .semantics { contentDescription = said },
    )

/** The cards that have every word typed, each leading to its section. */
@Composable
private fun Results(
    state: TeamState,
    way: Way,
    typed: String,
) {
    val pages = pageWords()
    val reader = state.settingsReader()
    val found = findSettings(reader, typed) { "${pages.titleOf(it)} ${pages.finding_words[it.key].orEmpty()}" }
    if (found.isEmpty()) {
        Say(pages.finding_none, color = LocalColors.current.muted)
        return
    }
    Card(padding = 12.dp, spacing = 4.dp) {
        found.forEach { card ->
            val section = card.section(reader)
            LinkRow(
                pages.titleOf(card),
                pages.settingsSections_names[section.key].orEmpty(),
                { way.go(settingsPlace(section)) },
                Modifier.testTag("found-${card.key}"),
                lead = { SectionLead(state, section) },
            )
        }
    }
}

/** The figure of a section; the profile has the face of the person. */
@Composable
private fun SectionLead(
    state: TeamState,
    section: SettingsSection,
) {
    if (section == SettingsSection.PERFIL) {
        YouFace(state, 28.dp)
        return
    }
    val (icon, tone) = LOOKS.getValue(section)
    Icon(icon, LocalColors.current.named(tone), size = 28.dp, lit = true)
}

private val LOOKS: Map<SettingsSection, Pair<Art, String>> =
    mapOf(
        SettingsSection.APARENCIA to (Icons.palette to "violet"),
        SettingsSection.AVISOS to (Icons.bell to "orange"),
        SettingsSection.SUGESTOES to (Icons.hand to "violet"),
        SettingsSection.PERMISSOES to (Icons.shield to "green"),
        SettingsSection.DADOS to (Icons.key to "orange"),
        SettingsSection.DISPOSITIVOS to (Icons.smartphone to "green"),
        SettingsSection.PROVEDORES to (Icons.cpu to "blue"),
        SettingsSection.BOTS to (Icons.users to "violet"),
        SettingsSection.PESSOAS to (Icons.users to "pink"),
        SettingsSection.SERVIDOR to (Icons.server to "orange"),
    )

/** The initial of the person in a round. */
@Composable
internal fun YouFace(
    state: TeamState,
    size: Dp,
) {
    val colors = LocalColors.current
    val name = state.myName.ifEmpty { LocalWords.current.owner }
    Box(Modifier.size(size).background(colors.pink, CircleShape), Alignment.Center) {
        val letters = if (size > 40.dp) LetterSizes.s22 else LetterSizes.s13
        Say(name.take(1).uppercase(), size = letters, color = colors.panel, weight = FontWeight.SemiBold)
    }
}

/** How each section stands, as the web says it. */
@Composable
private fun noteOf(
    activity: MainActivity,
    state: TeamState,
    settings: ServerSettings?,
    offering: Offering?,
    section: SettingsSection,
): String {
    val w = LocalWords.current
    val pages = pageWords()
    val about = pages.settingsSections_notes[section.key].orEmpty()
    return when (section) {
        SettingsSection.AVISOS -> {
            val notices = settings?.notices
            when {
                notices?.bot?.tied == true -> pages.notices_onTelegram
                notices?.number?.tied == true -> pages.notices_onWhatsapp
                notices?.slackBot?.tied == true -> pages.notices_onApp("Slack")
                notices?.discordBot?.tied == true -> pages.notices_onApp("Discord")
                activity.graph.choices.notices -> w.app_onThisPhone
                else -> pages.notices_off
            }
        }
        SettingsSection.SUGESTOES ->
            offering?.takeIf { it.on }?.let { "${pages.reachName(it.reach)}. ${pages.offering_howMany(timesOf(it.reach))}" } ?: about
        SettingsSection.DISPOSITIVOS -> settings?.let { pages.access_count(it.sessions.size) }.orEmpty()
        SettingsSection.PROVEDORES -> settings?.let { providers(state, it) }.orEmpty()
        SettingsSection.PESSOAS -> if (state.manages) pages.people_note else pages.divides_title
        SettingsSection.SERVIDOR -> {
            val at = settings?.backup?.at
            val copy = at?.takeIf { state.owns }?.let { "${pages.settingsPage_groups["backup"]}: ${writtenAt(it)}" }
            listOfNotNull(state.workspace?.serverName, copy).joinToString(". ")
        }
        else -> about
    }
}

@Composable
private fun providers(
    state: TeamState,
    settings: ServerSettings,
): String {
    val w = LocalWords.current
    val pages = pageWords()
    val connected = settings.engines.filter { it.account != null }.map { TOOL_NAMES[it.engine] ?: it.engine }
    val said =
        if (connected.isEmpty()) {
            pages.models_noneConnected
        } else {
            val list = ListFormatter.getInstance(Locale.forLanguageTag(w.language)).format(connected)
            pages.models_areConnected(list, connected.size)
        }
    if (!state.owns) return said
    val used = money(pages, w.language, state.workspace?.spend?.usedUsd ?: 0.0, state.workspace?.spend?.estimated == true)
    val limit = settings.limitUsd?.let { "$used ${pages.outOf(dollars(it, w.language))}" } ?: pages.form_used(used)
    return "$said. $limit"
}

@Composable
private fun Help(activity: MainActivity) {
    val w = LocalWords.current
    val pages = pageWords()
    val origin =
        activity.graph.session
            ?.server
            ?.origin
    if (origin != null) {
        Card(padding = 12.dp) {
            LinkRow(
                pages.helpDesk_title,
                "${pages.helpDesk_note}. ${w.app_opensOnWeb}",
                { open(activity, "$origin/#/configuracoes") },
                Modifier.testTag("web-help"),
                outside = true,
            )
        }
    }
    // The store asks for it inside the app too.
    Button(pages.account_privacy, { open(activity, pages.account_privacyPage) }, Modifier.fillMaxWidth().testTag("privacy"))
}

/** Forgets the server on this phone, with what tells it of things. */
internal fun leaveServer(activity: MainActivity) {
    Alive.stop(activity)
    Deliverer.unregister(activity)
    activity.graph.leave()
}

/** One of a few, side by side; they go on to the next line when the letters are large. */
@Composable
fun Choice(
    options: List<Pair<String, String>>,
    chosen: String,
    choose: (String) -> Unit,
) {
    FlowRow(Modifier.fillMaxWidth(), Arrangement.spacedBy(8.dp), Arrangement.spacedBy(8.dp)) {
        options.forEach { (value, label) ->
            Button(label, { choose(value) }, look = if (value == chosen) Look.Strong else Look.Outline, height = 44.dp)
        }
    }
}
