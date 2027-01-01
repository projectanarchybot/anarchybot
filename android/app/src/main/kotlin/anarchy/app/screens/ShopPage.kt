// The store (web/src/shop/ShopPage.svelte): the front with what is shown first, and every service, bot,
// ability, routine and flow of it.
package anarchy.app.screens

import anarchy.app.MainActivity
import anarchy.app.graph
import anarchy.app.ui.Button
import anarchy.app.ui.Card
import anarchy.app.ui.Check
import anarchy.app.ui.Field
import anarchy.app.ui.Look
import anarchy.app.ui.Say
import anarchy.app.ui.Sheet
import anarchy.app.ui.Submit
import anarchy.app.ui.Tag
import anarchy.app.ui.Title
import anarchy.shared.contract.BotSource
import anarchy.shared.contract.Connector
import anarchy.shared.contract.ListedService
import anarchy.shared.contract.ReadyBot
import anarchy.shared.contract.ServerSettings
import anarchy.shared.contract.SkillLine
import anarchy.shared.contract.SkillsOverview
import anarchy.shared.contract.StoreCommands
import anarchy.shared.generated.Icons
import anarchy.shared.generated.LetterSizes
import anarchy.shared.generated.PageWords
import anarchy.shared.generated.SkillLooks
import anarchy.shared.look.BotFace
import anarchy.shared.look.Icon
import anarchy.shared.look.LocalColors
import anarchy.shared.look.LocalWords
import anarchy.shared.look.named
import anarchy.shared.look.pageWords
import anarchy.shared.state.PageQuestions
import anarchy.shared.state.TeamState
import anarchy.shared.state.newId
import anarchy.shared.things.AUTOMATION_EXAMPLES
import anarchy.shared.things.FLOW_EXAMPLES
import anarchy.shared.things.ROUTINE_EXAMPLES
import anarchy.shared.things.ShopSkill
import anarchy.shared.things.Standing
import anarchy.shared.things.linkOf
import anarchy.shared.things.offeredTo
import anarchy.shared.things.ownOf
import anarchy.shared.things.partsOf
import anarchy.shared.things.plain
import anarchy.shared.things.saidIn
import anarchy.shared.things.slim
import anarchy.shared.things.standingIn
import anarchy.shared.things.withList
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.horizontalScroll
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.lazy.LazyListScope
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.rememberScrollState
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
import androidx.compose.ui.platform.testTag
import androidx.compose.ui.semantics.LiveRegionMode
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.liveRegion
import androidx.compose.ui.semantics.selected
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.unit.dp
import kotlinx.serialization.builtins.ListSerializer
import kotlinx.serialization.json.buildJsonObject
import kotlinx.serialization.json.put
import kotlinx.serialization.json.putJsonArray
import java.time.Instant

private val KINDS = listOf("all", "bots", "services", "skills", "routines")

/** A Monday: each week after it has its own highlight, the same for everybody. */
private val FIRST_WEEK = Instant.parse("2026-01-05T00:00:00Z").epochSecond
private const val WEEK_SECONDS = 7 * 24 * 60 * 60L

private const val SKILLS_FIRST = 5
private const val STRIP = 4

/** What one of the screens of the store has to hand. */
private class Store(
    val activity: MainActivity,
    val state: TeamState,
    val way: Way,
    val pages: PageWords,
    val tongue: String,
    val data: ShopData,
    val services: List<ListedService>,
    val settings: ServerSettings?,
    val ready: List<ReadyBot>,
    val skills: List<SkillLine>,
) {
    val connectors = settings?.connectors.orEmpty()
    val visible = services.offeredTo(settings, state.advanced, state.owns)
    val own = ownOf(services, connectors)

    fun standing(service: ListedService) = standingIn(service, services, settings)

    fun open(service: ListedService) = activity.graph.linking.open(Opened(service.key))

    /** Linked here: what was added by hand is listed with the others added by hand, only once. */
    val linked =
        visible.filter { service ->
            linkOf(service, connectors)?.let { it !in own } ?: (standing(service) != Standing.Off)
        }

    fun matches(
        service: ListedService,
        wanted: String,
    ): Boolean {
        val parts = services.partsOf(service).map { it.name }
        val words = service.saidIn(tongue, data.said).take(2)
        val subject = pages.shop_subjects[service.subject].orEmpty()
        return plain((listOf(service.name) + parts + words + subject).joinToString(" ")).contains(wanted)
    }

    /** Those the house made or the bots learned: what came from the store is shown with it. */
    val here = skills.filter { skill -> data.said.skills.none { plain(it.name) == plain(skill.name) } }

    fun kept(skill: ShopSkill) = skills.any { plain(it.name) == plain(skill.name) }
}

/** The arg of the page: nothing for the front, or one of the kinds, or `linked` for the services that are. */
@Composable
fun ShopScreen(
    activity: MainActivity,
    state: TeamState,
    way: Way,
    view: String,
) {
    val w = LocalWords.current
    val pages = pageWords()
    val tongue = tongue()
    FollowConnectors(activity, state)
    LaunchedEffect(state.workspace?.skillsRev) { activity.graph.tell { read(PageQuestions.skills) } }
    LaunchedEffect(Unit) { activity.graph.tell { read(PageQuestions.readyBots) } }
    val data = shopData(tongue)
    val settings = state.settings()
    val services =
        remember(data, settings?.store) {
            data
                ?.table
                ?.services
                ?.withList(settings?.store)
                .orEmpty()
        }
    val ready = state.readAs("readyBots", ListSerializer(ReadyBot.serializer())).orEmpty().filter { it.shelf != null }
    val skills = state.readAs("skills", SkillsOverview.serializer())?.skills.orEmpty()
    var query by rememberSaveable { mutableStateOf("") }
    var subject by rememberSaveable { mutableStateOf("all") }
    var every by rememberSaveable { mutableStateOf(false) }
    var putting by rememberSaveable(stateSaver = wired(ReadyBot.serializer())) { mutableStateOf<ReadyBot?>(null) }
    var adding by rememberSaveable(stateSaver = wired(ShopSkill.serializer())) { mutableStateOf<ShopSkill?>(null) }
    var own by rememberSaveable { mutableStateOf(false) }
    val kind = if (view == "linked") "services" else view.ifEmpty { "all" }

    PageList(activity, state, way, "prontos", "shop", spacing = 14) {
        if (data == null) {
            item { Say(pages.settingsPage_loading, color = LocalColors.current.muted) }
            return@PageList
        }
        val store = Store(activity, state, way, pages, tongue, data, services, settings, ready, skills)
        item { Field(query, { query = it }, pages.shop_search, Modifier.testTag("shopSearch"), leading = Icons.search) }
        item { Kinds(pages, kind) { way.replace(Place.Page("prontos", it.takeIf { one -> one != "all" }.orEmpty())) } }
        val wanted = plain(query.trim())
        when {
            wanted.isNotEmpty() -> results(store, wanted, { putting = it }, { adding = it })
            kind == "services" ->
                services(store, if (view == "linked") "linked" else subject, {
                    subject = it
                    if (view == "linked") way.replace(Place.Page("prontos", "services"))
                }) { own = true }
            kind == "bots" -> bots(store, store.ready) { putting = it }
            kind == "skills" -> skills(store, every, { every = true }) { adding = it }
            kind == "routines" -> item { Routines(state, way, pages) }
            else -> front(store) { putting = it }
        }
    }

    putting?.let { PutBot(activity, way, pages, it) { putting = null } }
    adding?.let { PutSkill(activity, state, pages, it) { adding = null } }
    if (own) AddOwn(activity, pages) { own = false }
}

@Composable
private fun Kinds(
    pages: PageWords,
    chosen: String,
    choose: (String) -> Unit,
) = Chips(KINDS.map { it to pages.shop_kinds[it].orEmpty() }, chosen, pages.shop_kindsLabel, choose)

/** One of a few in a row that rolls sideways, where they do not all fit. */
@Composable
private fun Chips(
    options: List<Pair<String, String>>,
    chosen: String,
    label: String,
    choose: (String) -> Unit,
) = Row(
    Modifier.fillMaxWidth().horizontalScroll(rememberScrollState()).semantics { contentDescription = label },
    Arrangement.spacedBy(8.dp),
) {
    options.forEach { (value, name) ->
        val on = value == chosen
        Button(
            name,
            { choose(value) },
            Modifier.testTag("chip:$value").semantics { selected = on },
            if (on) Look.Strong else Look.Outline,
            44.dp,
        )
    }
}

/** The name of a part of the page and, beside it, the way to all of it. */
@Composable
private fun Head(
    title: String,
    pages: PageWords,
    all: (() -> Unit)? = null,
) = Row(Modifier.fillMaxWidth().heightIn(min = 36.dp), verticalAlignment = Alignment.CenterVertically) {
    Box(Modifier.weight(1f)) { Title(title, size = LetterSizes.s16) }
    if (all != null) {
        val said = pages.shop_seeAllOf(title)
        Button(pages.shop_seeAll, all, Modifier.semantics { contentDescription = said }, Look.Quiet, 44.dp)
    }
}

private fun LazyListScope.front(
    store: Store,
    put: (ReadyBot) -> Unit,
) {
    val pages = store.pages
    val portuguese = store.tongue == "pt"

    fun go(view: String) = store.way.replace(Place.Page("prontos", view))
    if (store.ready.isNotEmpty()) {
        val week = Math.floorDiv(Instant.now().epochSecond - FIRST_WEEK, WEEK_SECONDS)
        val highlight = store.ready[Math.floorMod(week, store.ready.size.toLong()).toInt()]
        item { Highlight(store.state, pages, highlight) { put(highlight) } }
    }
    item {
        Card(spacing = 0.dp) {
            val first =
                store.linked.map { Front(it.name, it, null, store.standing(it) == Standing.Linked) } +
                    store.own.map { Front(it.name, null, it, it.on && it.error == null) }
            Head(pages.shop_linked, pages, { go("linked") }.takeIf { first.isNotEmpty() })
            if (first.isEmpty()) Say(pages.shop_nothingLinked, size = LetterSizes.s13, color = LocalColors.current.muted)
            first.take(3).forEach { one -> FrontLine(store, one) { go("linked") } }
        }
    }
    val brazil = store.visible.filter { portuguese && it.brazil }
    if (brazil.isNotEmpty()) {
        item { Head(pages.shop_brazil, pages) { go("services") } }
        item { Strip(store, brazil.take(STRIP)) }
    }
    item { Head(pages.shop_kinds["services"].orEmpty(), pages) { go("services") } }
    val shown =
        store.data.table.front
            .mapNotNull { key -> store.visible.find { it.key == key } }
    items(shown.chunked(STRIP), key = { row -> "front:${row.first().key}" }) { Strip(store, it) }
    if (store.ready.isNotEmpty()) {
        item { Head(pages.shop_kinds["bots"].orEmpty(), pages) { go("bots") } }
        bots(store, store.ready.take(3), put)
    }
}

private class Front(
    val name: String,
    val service: ListedService?,
    val connector: Connector?,
    val on: Boolean,
)

@Composable
private fun FrontLine(
    store: Store,
    one: Front,
    all: () -> Unit,
) {
    val colors = LocalColors.current
    val pages = store.pages
    Row(
        Modifier.fillMaxWidth().heightIn(min = 48.dp).clickable(role = Role.Button) { one.service?.let(store::open) ?: all() },
        Arrangement.spacedBy(10.dp),
        Alignment.CenterVertically,
    ) {
        val connector = one.connector
        if (connector != null) {
            ConnectorMark(store.activity, connector.id, connector.address, connector.icon, 32.dp)
        } else {
            ServiceMark(store.activity, one.service!!, 32.dp)
        }
        Say(one.name, Modifier.weight(1f), weight = FontWeight.Medium, lines = 1)
        when {
            one.on -> Tag(pages.shop_isLinked, "green", Icons.check)
            one.service != null -> Tag(pages.shop_enter)
            else -> Say(pages.shop_off, size = LetterSizes.s13, color = colors.muted)
        }
    }
}

/** Up to four marks side by side, each with its name under it. */
@Composable
private fun Strip(
    store: Store,
    services: List<ListedService>,
) = Row(Modifier.fillMaxWidth(), Arrangement.spacedBy(8.dp)) {
    services.forEach { service ->
        Column(
            Modifier
                .weight(1f)
                .clip(RoundedCornerShape(16.dp))
                .clickable(role = Role.Button) { store.open(service) }
                .testTag("service:${service.key}")
                .padding(vertical = 6.dp),
            Arrangement.spacedBy(8.dp),
            Alignment.CenterHorizontally,
        ) {
            ServiceMark(store.activity, service, 58.dp)
            Say(service.name, size = LetterSizes.s12, weight = FontWeight.Medium, align = TextAlign.Center, lines = 2)
        }
    }
    repeat(STRIP - services.size) { Box(Modifier.weight(1f)) }
}

/** One line of a list of services, opening its page. */
@Composable
fun ServiceRow(
    activity: MainActivity,
    pages: PageWords,
    tongue: String,
    data: ShopData,
    service: ListedService,
    standing: Standing,
    open: () -> Unit,
) {
    val colors = LocalColors.current
    val about = service.saidIn(tongue, data.said).firstOrNull().orEmpty()
    ShopLine({ ServiceMark(activity, service) }, service.name, about, Modifier.testTag("service:${service.key}"), open) {
        when (standing) {
            Standing.Linked -> Tag(pages.shop_isLinked, "green", Icons.check)
            Standing.Unfinished -> Tag(pages.shop_enter)
            Standing.Ended -> Tag(pages.shop_enter, "red")
            else -> Icon(Icons.chevronRight, colors.muted, size = 18.dp)
        }
    }
}

/** A mark, a name over what it is for and, at the end, how it stands. */
@Composable
private fun ShopLine(
    mark: @Composable () -> Unit,
    name: String,
    about: String,
    modifier: Modifier = Modifier,
    open: (() -> Unit)? = null,
    end: @Composable () -> Unit = {},
) {
    val colors = LocalColors.current
    val shape = RoundedCornerShape(20.dp)
    Row(
        modifier
            .fillMaxWidth()
            .heightIn(min = 68.dp)
            .clip(shape)
            .background(colors.card)
            .border(1.dp, colors.line, shape)
            .then(if (open == null) Modifier else Modifier.clickable(role = Role.Button, onClick = open))
            .padding(horizontal = 12.dp, vertical = 8.dp),
        Arrangement.spacedBy(12.dp),
        Alignment.CenterVertically,
    ) {
        mark()
        Column(Modifier.weight(1f)) {
            Say(name, weight = FontWeight.SemiBold, lines = 1)
            Say(about, size = LetterSizes.s13, color = colors.muted, lines = 2)
        }
        end()
    }
}

private fun LazyListScope.serviceLines(
    store: Store,
    title: String,
    list: List<ListedService>,
) {
    if (list.isEmpty()) return
    item(key = "title:$title") { Head(title, store.pages) }
    items(list, key = { "$title:${it.key}" }) { service ->
        ServiceRow(store.activity, store.pages, store.tongue, store.data, service, store.standing(service)) { store.open(service) }
    }
}

private fun LazyListScope.ownLines(
    store: Store,
    list: List<Connector>,
) {
    if (list.isEmpty()) return
    item { Head(store.pages.shop_own, store.pages) }
    items(list, key = { "own:${it.id}" }) { connector ->
        val pages = store.pages
        val said =
            connector.error?.let { pages.connectors_errors[it] }
                ?: connector.tools?.let(pages::connectors_tools)
                ?: if (connector.on) "" else pages.shop_off
        ShopLine({ ConnectorMark(store.activity, connector.id, connector.address, connector.icon) }, connector.name, said)
    }
}

private fun LazyListScope.services(
    store: Store,
    chip: String,
    choose: (String) -> Unit,
    add: () -> Unit,
) {
    val pages = store.pages
    val brazil = store.visible.filter { store.tongue == "pt" && it.brazil }
    val subjects =
        store.data.table.subjects
            .filter { one -> store.visible.any { it.subject == one } }
    val chips =
        listOf("all" to pages.shop_all, "linked" to pages.shop_linked) +
            listOfNotNull(("brazil" to pages.shop_brazil).takeIf { brazil.isNotEmpty() }) +
            subjects.map { it to pages.shop_subjects[it].orEmpty() }
    item { Chips(chips, chip, pages.shop_chips, choose) }
    when (chip) {
        "linked" -> serviceLines(store, pages.shop_linked, store.linked)
        "brazil" -> serviceLines(store, pages.shop_brazil, brazil)
        else -> {
            subjects.filter { chip == "all" || chip == it }.forEach { subject ->
                val list = store.visible.filter { it.subject == subject && !it.middle }
                serviceLines(store, pages.shop_subjects[subject].orEmpty(), list)
            }
            // What passes through another company comes last, apart from the rest.
            if (chip == "all" || chip == "work") serviceLines(store, pages.shop_middle, store.visible.filter { it.middle })
        }
    }
    if (chip == "linked" && store.linked.isEmpty() && store.own.isEmpty()) {
        item { Say(pages.shop_nothingLinked, color = LocalColors.current.muted) }
    }
    if (chip == "all" || chip == "linked") ownLines(store, store.own)
    if (store.state.owns) {
        item {
            Card {
                Say(pages.shop_notFound, weight = FontWeight.SemiBold)
                Say(pages.shop_addAny, size = LetterSizes.s13, color = LocalColors.current.muted)
                Button(pages.connectors_add, add, Modifier.testTag("addOwn"))
            }
        }
    }
}

/** What the card says a bot of the store may do, out of what it is given. */
private fun may(
    pages: PageWords,
    bot: ReadyBot,
): String {
    val reach = bot.shelf ?: return ""
    val parts =
        listOfNotNull(
            when {
                reach.calendar && reach.mail -> pages.ready_may_calendarAndMail
                reach.mail -> pages.ready_may_mail
                reach.calendar -> pages.ready_may_calendar
                else -> null
            },
            pages.ready_may_files.takeIf { reach.files },
            pages.ready_may_web.takeIf { reach.web },
            pages.ready_may_neverPays.takeIf { bot.key == "money" && reach.mail },
        )
    return parts.joinToString(". ").ifEmpty { pages.ready_may_listsOnly }
}

/** Whether the person has a bot of that job already. */
fun owned(
    state: TeamState,
    pages: PageWords,
    bot: ReadyBot,
): Boolean {
    val jobs = listOfNotNull(pages.ready_cards_title[bot.key], pages.laterBots_bots_job[bot.key]).map(::plain)
    return state.bots.any { plain(it.role) in jobs }
}

private fun LazyListScope.bots(
    store: Store,
    list: List<ReadyBot>,
    put: (ReadyBot) -> Unit,
) = items(list, key = { "bot:${it.key}" }) { bot ->
    val pages = store.pages
    val colors = LocalColors.current
    val reach = bot.shelf ?: return@items
    val title = pages.ready_cards_title[bot.key].orEmpty()
    Card(spacing = 0.dp) {
        Row(horizontalArrangement = Arrangement.spacedBy(14.dp), verticalAlignment = Alignment.CenterVertically) {
            BotFace(reach.shape, colors.named(reach.color), size = 52.dp, state = "resting")
            Column(Modifier.weight(1f)) {
                Say(title, weight = FontWeight.SemiBold)
                Say(pages.ready_cards_detail[bot.key].orEmpty(), size = LetterSizes.s13, color = colors.muted)
                Say(may(pages, bot), size = LetterSizes.s12, color = colors.muted)
            }
            if (owned(store.state, pages, bot)) {
                Tag(pages.ready_owned, "green")
            } else if (store.state.participates) {
                val said = pages.ready_putNamed(title)
                Button(pages.ready_put, { put(bot) }, Modifier.testTag("put:${bot.key}").semantics { contentDescription = said })
            }
        }
    }
}

private fun LazyListScope.skills(
    store: Store,
    every: Boolean,
    all: () -> Unit,
    add: (ShopSkill) -> Unit,
) {
    val pages = store.pages
    item { Head(pages.shop_here, pages) }
    if (store.here.isEmpty()) item { Say(pages.shop_noSkills, color = LocalColors.current.muted) }
    ofHere(store.here)
    val ours = store.data.said.skills
    item { Head(pages.shop_fromStore, pages, all.takeIf { !every && ours.size > SKILLS_FIRST }) }
    stored(store, if (every) ours else ours.take(SKILLS_FIRST), add)
}

private fun LazyListScope.ofHere(list: List<SkillLine>) =
    items(list, key = { "here:${it.id}" }) { ShopLine({ Tile(skillArt(it.icon), it.color, 42.dp) }, it.name, it.about) }

private fun LazyListScope.stored(
    store: Store,
    list: List<ShopSkill>,
    add: (ShopSkill) -> Unit,
) = items(list, key = { "store:${it.key}" }) { skill ->
    val pages = store.pages
    val look = SkillLooks.getValue(skill.key)
    ShopLine({ Tile(look.icon, look.tone, 42.dp) }, skill.name, skill.about) {
        if (store.kept(skill)) {
            Tag(pages.ready_owned, "green", Icons.check)
        } else if (store.state.participates) {
            val said = pages.ready_putNamed(skill.name)
            Button(pages.ready_put, { add(skill) }, Modifier.testTag("add:${skill.key}").semantics { contentDescription = said })
        }
    }
}

private fun LazyListScope.results(
    store: Store,
    wanted: String,
    put: (ReadyBot) -> Unit,
    add: (ShopSkill) -> Unit,
) {
    val pages = store.pages

    fun has(
        title: String,
        detail: String,
    ) = plain("$title $detail").contains(wanted)
    val services = store.visible.filter { store.matches(it, wanted) }
    val bots = store.ready.filter { has(pages.ready_cards_title[it.key].orEmpty(), pages.ready_cards_detail[it.key].orEmpty()) }
    val here = store.here.filter { has(it.name, it.about) }
    val stored =
        store.data.said.skills
            .filter { has(it.name, it.about) }
    val count = services.size + bots.size + here.size + stored.size
    item {
        Say(
            if (count == 0) pages.ready_none else pages.shop_results(count),
            Modifier.semantics { liveRegion = LiveRegionMode.Polite },
            color = LocalColors.current.muted,
        )
    }
    serviceLines(store, pages.shop_kinds["services"].orEmpty(), services)
    if (bots.isNotEmpty()) {
        item { Head(pages.ready_bots, pages) }
        bots(store, bots, put)
    }
    if (here.isNotEmpty() || stored.isNotEmpty()) item { Head(pages.shop_kinds["skills"].orEmpty(), pages) }
    ofHere(here)
    stored(store, stored, add)
}

/** The ready ones of each app, which its own form opens filled and saves only when the person says. */
@Composable
private fun Routines(
    state: TeamState,
    way: Way,
    pages: PageWords,
) {
    val w = LocalWords.current

    fun open(
        app: String,
        ready: Any,
    ) = way.go(Place.Page(app, "$NEW_ONE:$ready"))
    Column(Modifier.fillMaxWidth(), Arrangement.spacedBy(12.dp)) {
        Head(pages.routinesPage_examplesTitle, pages)
        val routines = ROUTINE_EXAMPLES.map { exampleWords(pages, it.key).first to briefWhen(w, pages, it.at) }
        Examples(state, routines, ROUTINE_EXAMPLES.map { it.color }) { name ->
            open("rotinas", ROUTINE_EXAMPLES[routines.indexOfFirst { it.first == name }].key)
        }
        Head(pages.automations_examplesTitle, pages)
        val names = pages.automations_examples_name
        val does = pages.automations_examples_does.map { pages.automations_sentence(pages.automations_aBot, it) }
        Examples(state, names.zip(does), AUTOMATION_EXAMPLES.map { it.second }) { open("automacoes", names.indexOf(it)) }
        Head(pages.flows_examplesTitle, pages)
        val flows = FLOW_EXAMPLES.indices.map { sampleWords(pages, it).first }
        val steps = FLOW_EXAMPLES.map { pages.flows_steps(it.who.size) }
        Examples(state, flows.zip(steps), FLOW_EXAMPLES.map { it.color }) { open("fluxos", flows.indexOf(it)) }
    }
}

/** A bot of the store arrives as any that comes in a file: shown whole before it is accepted. */
@Composable
private fun PutBot(
    activity: MainActivity,
    way: Way,
    pages: PageWords,
    bot: ReadyBot,
    onClose: () -> Unit,
) {
    val picked =
        remember(bot.key) {
            val file =
                buildJsonObject {
                    put("anarchyBots", 1)
                    putJsonArray("bots") {
                        add(
                            buildJsonObject {
                                put("name", pages.laterBots_bots_name[bot.key].orEmpty())
                                put("role", pages.ready_cards_title[bot.key].orEmpty())
                                put("instructions", pages.laterBots_bots_instructions[bot.key].orEmpty())
                                put("shape", bot.shelf?.shape.orEmpty())
                                put("color", bot.shelf?.color.orEmpty())
                            },
                        )
                    }
                }
            Picked(listOf(slim(BotSource("bot.json", file.toString()))))
        }
    Receive(activity, way, picked, onClose)
}

/** Which bots learn a skill of the store. */
@Composable
private fun PutSkill(
    activity: MainActivity,
    state: TeamState,
    pages: PageWords,
    skill: ShopSkill,
    onClose: () -> Unit,
) {
    val colors = LocalColors.current
    var chosen by remember(skill.key) { mutableStateOf(emptySet<String>()) }
    var saving by remember(skill.key) { mutableStateOf(false) }
    var refused by remember(skill.key) { mutableStateOf("") }
    val id = remember(skill.key) { newId() }
    Sheet(skill.name, onClose) {
        Say(skill.about, color = colors.muted)
        state.bots.forEach { bot ->
            Check(bot.name, bot.id in chosen, lead = { BotFace(bot.shape, colors.named(bot.color), size = 32.dp) }) { on ->
                chosen = if (on) chosen + bot.id else chosen - bot.id
            }
        }
        Note(Icons.shield, pages.ready_nothingNew)
        Failure(refused)
        Submit(
            pages.ready_put,
            {
                saving = true
                val look = SkillLooks.getValue(skill.key)
                val command =
                    StoreCommands.putSkill(id, skill.name, skill.about, skill.text, look.mark, look.tone, chosen.toList())
                activity.change(command, {
                    saving = false
                    refused = it
                }) {
                    activity.graph.tell { read(PageQuestions.skills) }
                    onClose()
                }
            },
            Modifier.testTag("skillPut"),
            enabled = chosen.isNotEmpty() && !saving,
        )
        Button(LocalWords.current.cancel, onClose, Modifier.fillMaxWidth(), Look.Quiet)
    }
}

/** A service that is not in the store, as web/src/settings/ConnectorDialog.svelte adds it. */
@Composable
private fun AddOwn(
    activity: MainActivity,
    pages: PageWords,
    onClose: () -> Unit,
) {
    val w = LocalWords.current
    var name by rememberSaveable { mutableStateOf("") }
    var address by rememberSaveable { mutableStateOf("") }
    var saving by remember { mutableStateOf(false) }
    var refused by remember { mutableStateOf("") }
    val id = rememberSaveable { newId() }
    Sheet(pages.connectors_add, onClose) {
        Field(name, { name = it }, w.form_name, Modifier.testTag("ownName"))
        Field(address, { address = it }, pages.connectors_address, Modifier.testTag("ownAddress"))
        Failure(refused)
        Submit(
            w.form_save,
            {
                saving = true
                activity.change(StoreCommands.putConnector(id, name.trim(), address.trim(), true), {
                    saving = false
                    refused = it
                }) {
                    activity.graph.tell { read(PageQuestions.settings) }
                    onClose()
                }
            },
            Modifier.testTag("ownSave"),
            enabled = !saving && name.isNotBlank() && address.isNotBlank(),
        )
        Button(w.cancel, onClose, Modifier.fillMaxWidth(), Look.Quiet)
    }
}
