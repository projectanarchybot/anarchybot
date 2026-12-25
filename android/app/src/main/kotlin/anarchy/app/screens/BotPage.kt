// The bots and the page of one (web/src/agents): its look, its name, what it does, how it talks,
// what it may do on its own, what it may use, its model and who it may ask.
package anarchy.app.screens

import anarchy.app.MainActivity
import anarchy.app.graph
import anarchy.app.ui.Button
import anarchy.app.ui.Card
import anarchy.app.ui.Choice
import anarchy.app.ui.Confirm
import anarchy.app.ui.Field
import anarchy.app.ui.Look
import anarchy.app.ui.Pick
import anarchy.app.ui.Say
import anarchy.app.ui.Segmented
import anarchy.app.ui.Switch
import anarchy.app.ui.Title
import anarchy.app.ui.Toggle
import anarchy.shared.contract.Agent
import anarchy.shared.contract.BotCommands
import anarchy.shared.contract.Made
import anarchy.shared.contract.PageCommands
import anarchy.shared.generated.Art
import anarchy.shared.generated.Icons
import anarchy.shared.generated.LetterSizes
import anarchy.shared.generated.PageWords
import anarchy.shared.look.BotFace
import anarchy.shared.look.Icon
import anarchy.shared.look.LocalColors
import anarchy.shared.look.LocalWords
import anarchy.shared.look.named
import anarchy.shared.look.pageWords
import anarchy.shared.state.PageQuestions
import anarchy.shared.state.TeamState
import anarchy.shared.state.stateOf
import anarchy.shared.things.planOf
import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.testTag
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import kotlinx.serialization.builtins.ListSerializer
import kotlinx.serialization.json.JsonArray
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.JsonPrimitive
import kotlinx.serialization.json.booleanOrNull
import kotlinx.serialization.json.contentOrNull
import kotlinx.serialization.json.doubleOrNull
import kotlinx.serialization.json.jsonArray
import kotlinx.serialization.json.jsonObject
import kotlinx.serialization.json.jsonPrimitive

/** How deep one bot may ask another, as web/src/lib/protocol.ts says. */
private const val DEEPEST = 3

@Composable
fun BotsScreen(
    activity: MainActivity,
    state: TeamState,
    way: Way,
) {
    val w = LocalWords.current
    val colors = LocalColors.current
    val actions =
        @Composable {
            if (state.participates) AddButton(w.form_newAgent, "addBot") { way.go(Place.NewBot) }
        }
    PageList(activity, state, way, "agentes", "bots", actions, 10) {
        items(state.bots, key = { it.id }) { bot ->
            Card(Modifier.clickable(role = Role.Button) { way.go(Place.Page("agentes", bot.id)) }) {
                Faced(bot, 40.dp) {
                    Say(bot.name, weight = FontWeight.SemiBold, lines = 1)
                    if (bot.role.isNotEmpty()) Say(bot.role, size = LetterSizes.s13, color = colors.muted, lines = 2)
                }
            }
        }
    }
}

@Composable
fun BotScreen(
    activity: MainActivity,
    state: TeamState,
    way: Way,
    id: String,
) {
    val w = LocalWords.current
    LaunchedEffect(id) { activity.graph.tell { read(PageQuestions.profile(id)) } }
    val told = state.readAs("profile:$id", JsonObject.serializer())
    if (told == null) {
        PageList(activity, state, way, "agentes", "bot") {}
    } else {
        BotForm(activity, state, way, id, told)
    }
}

private fun JsonObject.text(key: String): String = get(key)?.jsonPrimitive?.contentOrNull.orEmpty()

private fun JsonObject.on(key: String): Boolean = get(key)?.jsonPrimitive?.booleanOrNull == true

private fun JsonObject.part(key: String): JsonObject = get(key)?.jsonObject ?: JsonObject(emptyMap())

private fun JsonObject.with(
    key: String,
    value: String,
): JsonObject = JsonObject(this + (key to JsonPrimitive(value)))

@Composable
private fun BotForm(
    activity: MainActivity,
    state: TeamState,
    way: Way,
    id: String,
    told: JsonObject,
) {
    val w = LocalWords.current
    val pages = pageWords()
    val colors = LocalColors.current
    val draft = rememberDraft(JsonObject.serializer(), told)
    val profile = draft.value
    var removing by rememberSaveable { mutableStateOf(false) }
    var copying by rememberSaveable { mutableStateOf(false) }
    var sendingTeam by rememberSaveable { mutableStateOf(false) }
    var tab by rememberSaveable { mutableStateOf("profile") }
    LaunchedEffect(id, state.workspace?.pagesRev) { activity.graph.tell { read(PageQuestions.madeBy(id)) } }
    // Only of one that made something is there a second tab.
    val made = state.readAs("madeBy:$id", ListSerializer(Made.serializer())).orEmpty().isNotEmpty()
    val team = state.bots.filter { !it.retired && !it.useOnly }
    var saved by rememberSaveable { mutableStateOf(false) }
    val bot = state.agent(id)
    // A bot lent only to be used is not changed, as who only reads changes none.
    val mayChange = state.participates && !bot.useOnly
    // How the assistant talks is of the person and not of the bot.
    val assistant = id == state.assistantId
    LaunchedEffect(assistant) { if (assistant) activity.graph.tell { read(PageQuestions.persona) } }
    val persona = state.readAs("persona", JsonObject.serializer()).takeIf { assistant }
    var picked by rememberSaveable { mutableStateOf<String?>(null) }
    val talk = picked ?: talkOf(persona?.text("length").orEmpty())
    val talked = persona != null && talk != talkOf(persona.text("length"))

    fun change(changed: JsonObject) {
        saved = false
        draft.change(changed)
    }

    fun set(
        key: String,
        value: String,
    ) = change(profile.with(key, value))

    fun save() {
        val sent = profile.with("name", profile.text("name").trim())
        activity.change(BotCommands.updateAgent(id, sent), { draft.failure = it }) {
            draft.keep(sent)
            saved = true
            if (talked) {
                val (manner, length) = TALKS.getValue(talk)
                val next = persona.orEmpty().let { JsonObject(it).with("manner", manner).with("length", length) }
                activity.change(BotCommands.setPersona(next), { draft.failure = it }) {
                    activity.graph.tell { read(PageQuestions.persona) }
                }
            }
        }
    }

    val dirty = draft.dirty || talked
    SideForm(
        "botForm",
        w.form_name,
        FormState(profile.text("name"), dirty, profile.text("name").isBlank(), draft.told(state), mayChange),
        rename = { set("name", it) },
        save = ::save,
        leave = way::back,
        run = null,
        removal = null,
        top = {
            if (state.participates) {
                Button(
                    pages.form_talkToIt,
                    {
                        val latest = state.workspace?.conversations?.find { it.agentIds == listOf(id) }
                        way.go(if (latest == null) Place.Chat(null, listOf(id)) else Place.Chat(latest.id))
                    },
                    look = Look.Strong,
                    height = 44.dp,
                    icon = Icons.messageCircle,
                )
            }
            if (mayChange) {
                val first =
                    listOfNotNull(
                        Choice(pages.sharing_duplicate) { copying = true },
                        Choice(pages.sharing_download) { copying = true },
                        Choice(pages.sharing_team) { sendingTeam = true }.takeIf { team.size > 1 },
                    )
                BotCare(activity, state, bot, { draft.failure = it }, first) { way.back() }
            }
        },
    ) {
        if (made) {
            val tabs = listOf("profile" to pages.livePages_tabs_profile, "made" to pages.livePages_tabs_made)
            Segmented(pages.livePages_tabs_label, tabs, tab, { tab = it }, Modifier.testTag("botTabs"))
            if (tab == "made") {
                MadeList(activity, state, way, id)
                return@SideForm
            }
        }
        Row(horizontalArrangement = Arrangement.spacedBy(16.dp), verticalAlignment = Alignment.CenterVertically) {
            val doing = state.stateOf(id, System.currentTimeMillis())
            BotFace(profile.text("shape"), colors.named(profile.text("color")), size = 64.dp, state = doing)
            Column {
                Title(profile.text("name").ifEmpty { pages.form_newAgent })
                if (profile.text("role").isNotEmpty()) Say(profile.text("role"), color = colors.muted, lines = 2)
            }
        }
        Column(
            Modifier.fillMaxWidth().background(colors.field, RoundedCornerShape(28.dp)).padding(16.dp),
            Arrangement.spacedBy(16.dp),
            Alignment.CenterHorizontally,
        ) {
            BotFace(profile.text("shape"), colors.named(profile.text("color")), size = 148.dp, state = "listening")
            LookPicker(profile.text("shape"), profile.text("color"), { set("shape", it) }, labelled = false) { set("color", it) }
        }
        Say(w.form_name, weight = FontWeight.Medium)
        Field(profile.text("name"), { set("name", it) }, w.form_name, Modifier.testTag("formName"), boxed = true)
        if (state.advanced) {
            Say(pages.form_role, weight = FontWeight.Medium)
            Field(profile.text("role"), { set("role", it) }, pages.form_rolePlaceholder, boxed = true)
        }
        Say(if (state.advanced) pages.form_instructions else w.form_does, weight = FontWeight.Medium)
        Field(
            profile.text("instructions"),
            { set("instructions", it) },
            pages.form_instructionsPlaceholder,
            Modifier.testTag("botDoes"),
            lines = 6,
            boxed = true,
        )
        Say(pages.form_doesHelp, size = LetterSizes.s13, color = colors.muted)
        if (persona != null) Talk(pages, talk) { picked = it }
        if (state.workspace?.voice == "on") {
            Voice(activity, profile.text("voice").ifEmpty { "eve" }) { set("voice", it) }
        }
        Autonomy(pages, state.advanced, profile.text("autonomy")) { set("autonomy", it) }
        val tools = profile.part("tools")
        val connectors = tools["connectors"]?.jsonArray?.map { it.jsonPrimitive.contentOrNull.orEmpty() }.orEmpty()
        val browses = tools.on("browser") || tools.on("web")
        if (mayChange) TrustCards(activity, state, id, profile.text("autonomy"), connectors, browses)
        Tools(pages, state.advanced, state.workspace?.browser == true, tools) { change(JsonObject(profile + ("tools" to it))) }
        if (state.workspace?.people?.isNotEmpty() == true) BotUseCard(activity, state, id, bot.name)
        BotRoutines(activity, state, way, id)
        DeedsCard(activity, state, id)
        if (state.advanced) {
            Model(state, bot, profile.text("engine"), profile.text("model"), profile.text("folder"), {
                change(if (it.isEmpty()) JsonObject(profile - "folder") else profile.with("folder", it))
            }) { engine, model ->
                change(profile.with("engine", engine).with("model", model))
            }
            if (state.owns) {
                Limit(bot, profile["limitUsd"]?.jsonPrimitive?.doubleOrNull, profile.text("model")) {
                    change(JsonObject(if (it == null) profile - "limitUsd" else profile + ("limitUsd" to JsonPrimitive(it))))
                }
            }
            val known = tools["skills"]?.jsonArray?.map { it.jsonPrimitive.contentOrNull.orEmpty() }.orEmpty()
            Skills(activity, state, known) { next ->
                val kept = JsonObject(tools + ("skills" to JsonArray(next.map(::JsonPrimitive))))
                change(JsonObject(profile + ("tools" to kept)))
            }
            Team(pages, state.bots.filter { it.id != id }, profile.part("team")) { change(JsonObject(profile + ("team" to it))) }
        }
        if (saved && !dirty) Say(pages.form_saved, size = LetterSizes.s13, color = colors.muted)
        if (mayChange) Button(w.form_removeConfirm(bot.name), { removing = true }, look = Look.Quiet, height = 44.dp)
    }
    if (sendingTeam) TakeTeam(activity, state, team, { sendingTeam = false }) { draft.failure = it }
    if (copying) {
        BotDuplicate(activity, bot, { copying = false }, { draft.failure = it }) { way.go(Place.Page("agentes", it)) }
    }
    if (removing) {
        Confirm(Icons.trash, w.form_removeTitle(bot.name), pages.form_removeText, w.form_removeConfirm(bot.name), {
            removing = false
            activity.change(BotCommands.removeAgent(id), { draft.failure = it }) { way.back() }
        }, { removing = false })
    }
}

/** What the bot may do without asking. */
@Composable
private fun Autonomy(
    pages: PageWords,
    advanced: Boolean,
    chosen: String,
    choose: (String) -> Unit,
) {
    val names =
        if (advanced) {
            listOf(
                Triple("read", pages.form_autonomyNames_read, pages.form_autonomyHelp_read),
                Triple("careful", pages.form_autonomyNames_careful, pages.form_autonomyHelp_careful),
                Triple("ask", pages.form_autonomyNames_ask, pages.form_autonomyHelp_ask),
                Triple("act", pages.form_autonomyNames_act, pages.form_autonomyHelp_act),
            )
        } else {
            listOf(
                Triple("read", pages.form_beforeNames_read, pages.form_beforeHelp_read),
                Triple("careful", pages.form_beforeNames_careful, pages.form_beforeHelp_careful),
                Triple("ask", pages.form_beforeNames_ask, pages.form_beforeHelp_ask),
                Triple("act", pages.form_beforeNames_act, pages.form_beforeHelp_act),
            )
        }
    val title = if (advanced) pages.form_autonomy else pages.form_before
    Card {
        Title(title, size = LetterSizes.s16)
        Segmented(title, names.map { it.first to it.second }, chosen, choose, columns = 2)
        Say(names.find { it.first == chosen }?.third.orEmpty(), size = LetterSizes.s13, color = LocalColors.current.muted)
    }
}

/** What the bot may use. Files and commands are of who works with code, asked about with everything shown. */
@Composable
private fun Tools(
    pages: PageWords,
    advanced: Boolean,
    /** A browser for the bots is on the server. */
    installed: Boolean,
    tools: JsonObject,
    change: (JsonObject) -> Unit,
) {
    val colors = LocalColors.current
    val all =
        listOf(
            Tool("mail", Icons.mail, "blue", pages.form_toolNames_mail, pages.form_toolHelp_mail),
            Tool("calendar", Icons.calendar, "red", pages.form_toolNames_calendar, pages.form_toolHelp_calendar),
            Tool("files", Icons.filePen, "yellow", pages.form_toolNames_files, pages.form_toolHelp_files),
            Tool("commands", Icons.squareTerminal, "orange", pages.form_toolNames_commands, pages.form_toolHelp_commands),
            Tool("web", Icons.globe, "blue", pages.form_toolNames_web, pages.form_toolHelp_web),
            Tool("browser", Icons.appWindow, "violet", pages.form_toolNames_browser, pages.form_toolHelp_browser),
        )
    Card {
        Title(if (advanced) pages.form_tools else pages.form_appsUsed, size = LetterSizes.s16)
        all.filter { advanced || (it.key != "files" && it.key != "commands") }.forEach { tool ->
            // Without one on the machine of the server, the line says what to install.
            val missing = tool.key == "browser" && !installed
            val help = if (missing) pages.form_noBrowser else tool.help
            val lead = @Composable { Icon(tool.art, colors.named(tool.tone), size = 36.dp, lit = true) }
            Switch(tool.name, tools.on(tool.key), help, lead, !missing) {
                change(JsonObject(tools + (tool.key to JsonPrimitive(it))))
            }
        }
    }
}

private class Tool(
    val key: String,
    val art: Art,
    val tone: String,
    val name: String,
    val help: String,
)

/** Who it may ask. None chosen means anyone, so taking the last one out stops it from asking. */
@Composable
private fun Team(
    pages: PageWords,
    others: List<Agent>,
    team: JsonObject,
    change: (JsonObject) -> Unit,
) {
    val colors = LocalColors.current
    val delegates = team.on("delegates")
    val calls = team["calls"]?.jsonArray?.map { it.jsonPrimitive.contentOrNull.orEmpty() }.orEmpty()
    val called = calls.ifEmpty { others.map { it.id } }

    fun with(vararg changed: Pair<String, kotlinx.serialization.json.JsonElement>) = change(JsonObject(team + changed))

    fun call(
        agentId: String,
        on: Boolean,
    ) {
        val next = if (on) called + agentId else called - agentId
        if (others.none { it.id in next }) {
            with("delegates" to JsonPrimitive(false), "calls" to JsonArray(emptyList()))
        } else {
            val kept = if (others.all { it.id in next }) emptyList() else next
            with("calls" to JsonArray(kept.map(::JsonPrimitive)))
        }
    }

    Card {
        Title(pages.team_title, size = LetterSizes.s16)
        val help = if (others.isEmpty()) pages.team_alone else pages.team_delegatesHelp
        Switch(pages.team_delegates, delegates, help) { with("delegates" to JsonPrimitive(it && others.isNotEmpty())) }
        if (delegates && others.isNotEmpty()) {
            Say(pages.team_canCall, weight = FontWeight.Medium)
            others.forEach { other ->
                Switch(other.name, other.id in called, lead = { BotFace(other.shape, colors.named(other.color), size = 32.dp) }) {
                    call(other.id, it)
                }
            }
            val depth = team["depth"]?.jsonPrimitive?.doubleOrNull?.toInt() ?: DEEPEST
            Say(pages.team_depth, weight = FontWeight.Medium)
            Pick(pages.team_depth, (1..DEEPEST).map { it.toString() to pages.team_upTo(it) }, depth.toString()) {
                with("depth" to JsonPrimitive(it.toInt()))
            }
            Say(pages.team_depthHelp, size = LetterSizes.s13, color = colors.muted)
            Say(pages.team_fallback, weight = FontWeight.Medium)
            val fallbacks = listOf("" to pages.team_nobody) + others.map { it.id to it.name }
            Pick(pages.team_fallback, fallbacks, team.text("fallback")) {
                change(JsonObject(if (it.isEmpty()) team - "fallback" else team + ("fallback" to JsonPrimitive(it))))
            }
            Say(pages.team_fallbackHelp, size = LetterSizes.s13, color = colors.muted)
        }
    }
}

/** What the bot does without being asked, with the switch of each. */
@Composable
private fun BotRoutines(
    activity: MainActivity,
    state: TeamState,
    way: Way,
    id: String,
) {
    val w = LocalWords.current
    val pages = pageWords()
    val colors = LocalColors.current
    val routines =
        routinesOf(activity, state)
            ?.list
            .orEmpty()
            .filter { it.agentId == id }
    Card(radius = 24.dp, padding = 20.dp) {
        Title(pages.form_unasked, size = LetterSizes.s16)
        routines.forEach { routine ->
            Row(Modifier.fillMaxWidth(), Arrangement.spacedBy(12.dp), Alignment.CenterVertically) {
                Column(Modifier.weight(1f).clickable(role = Role.Button) { way.go(Place.Page("rotinas", routine.id)) }) {
                    Say(routine.name, weight = FontWeight.SemiBold, lines = 2)
                    Say(briefWhen(w, pages, routine.`when`), size = LetterSizes.s13, color = colors.muted)
                }
                Toggle(pages.routinesPage_turn(routine.name), routine.on, state.participates) { on ->
                    activity.graph.tell { write(PageCommands.putRoutine(planOf(routine.copy(on = on)))) }
                }
            }
        }
        if (state.participates) {
            Button(pages.form_newUnasked, { way.go(Place.Page("rotinas", NEW_ONE)) }, height = 44.dp, icon = Icons.plus)
        }
    }
}
