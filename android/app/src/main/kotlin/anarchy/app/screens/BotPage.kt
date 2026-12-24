// The bots and the page of one (web/src/agents): its look, its name, what it does, what it may do on
// its own, what it may use and who it may ask. The model, the skills, the voice and the way of
// talking are chosen on the web.
package anarchy.app.screens

import anarchy.app.MainActivity
import anarchy.app.graph
import anarchy.app.ui.Button
import anarchy.app.ui.Card
import anarchy.app.ui.Confirm
import anarchy.app.ui.Field
import anarchy.app.ui.Option
import anarchy.app.ui.Pick
import anarchy.app.ui.Say
import anarchy.app.ui.Switch
import anarchy.app.ui.Title
import anarchy.shared.contract.Agent
import anarchy.shared.contract.BotCommands
import anarchy.shared.generated.Icons
import anarchy.shared.generated.LetterSizes
import anarchy.shared.generated.PageWords
import anarchy.shared.look.BotFace
import anarchy.shared.look.LocalColors
import anarchy.shared.look.LocalWords
import anarchy.shared.look.named
import anarchy.shared.look.pageWords
import anarchy.shared.state.PageQuestions
import anarchy.shared.state.TeamState
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.selection.selectableGroup
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.testTag
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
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
    var saved by rememberSaveable { mutableStateOf(false) }
    val bot = state.agent(id)
    val mayChange = state.participates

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
        }
    }

    val dirty = draft.dirty
    SideForm(
        "botForm",
        w.form_name,
        FormState(profile.text("name"), dirty, profile.text("name").isBlank(), draft.told(state), mayChange),
        rename = { set("name", it) },
        save = ::save,
        leave = way::back,
        run = null,
        more = { if (mayChange) BotCare(activity, state, bot, { draft.failure = it }) { way.back() } },
        removal =
            if (mayChange) {
                Removal(bot.name, pages.form_removeText) { removing = true }
            } else {
                null
            },
    ) {
        Card {
            BotFace(profile.text("shape"), colors.named(profile.text("color")), size = 88.dp)
            LookPicker(profile.text("shape"), profile.text("color"), { set("shape", it) }) { set("color", it) }
        }
        if (state.advanced) {
            Heading(pages.form_role)
            Field(profile.text("role"), { set("role", it) }, pages.form_role)
        }
        Heading(if (state.advanced) pages.form_instructions else w.form_does)
        Field(profile.text("instructions"), { set("instructions", it) }, w.form_does, Modifier.testTag("botDoes"), lines = 6)
        Say(pages.form_doesHelp, size = LetterSizes.s13, color = colors.muted)
        Autonomy(pages, state.advanced, profile.text("autonomy")) { set("autonomy", it) }
        Tools(pages, state.advanced, profile.part("tools")) { change(JsonObject(profile + ("tools" to it))) }
        if (state.advanced) {
            Team(pages, state.bots.filter { it.id != id }, profile.part("team")) { change(JsonObject(profile + ("team" to it))) }
        }
        if (saved && !dirty) Say(pages.form_saved, size = LetterSizes.s13, color = colors.muted)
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
        Column(Modifier.selectableGroup()) {
            names.forEach { (value, name) -> Option(name, value == chosen, { choose(value) }) }
        }
        Say(names.find { it.first == chosen }?.third.orEmpty(), size = LetterSizes.s13, color = LocalColors.current.muted)
    }
}

/** What the bot may use. Files and commands are of who works with code, asked about with everything shown. */
@Composable
private fun Tools(
    pages: PageWords,
    advanced: Boolean,
    tools: JsonObject,
    change: (JsonObject) -> Unit,
) {
    val all =
        listOf(
            Triple("mail", pages.form_toolNames_mail, pages.form_toolHelp_mail),
            Triple("calendar", pages.form_toolNames_calendar, pages.form_toolHelp_calendar),
            Triple("files", pages.form_toolNames_files, pages.form_toolHelp_files),
            Triple("commands", pages.form_toolNames_commands, pages.form_toolHelp_commands),
            Triple("web", pages.form_toolNames_web, pages.form_toolHelp_web),
            Triple("browser", pages.form_toolNames_browser, pages.form_toolHelp_browser),
        )
    Card {
        Title(if (advanced) pages.form_tools else pages.form_appsUsed, size = LetterSizes.s16)
        all.filter { advanced || (it.first != "files" && it.first != "commands") }.forEach { (key, name, help) ->
            Switch(name, tools.on(key), help) { change(JsonObject(tools + (key to JsonPrimitive(it)))) }
        }
    }
}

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
