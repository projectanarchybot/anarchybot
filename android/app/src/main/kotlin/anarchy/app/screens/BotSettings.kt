// The parts of the page of a bot that say how it answers: how it talks, its voice, its model, the
// limit of its own and the skills it knows (web/src/agents).
package anarchy.app.screens

import anarchy.app.MainActivity
import anarchy.app.graph
import anarchy.app.ui.Card
import anarchy.app.ui.Field
import anarchy.app.ui.IconButton
import anarchy.app.ui.Meter
import anarchy.app.ui.Pick
import anarchy.app.ui.Say
import anarchy.app.ui.Segmented
import anarchy.app.ui.Switch
import anarchy.app.ui.Title
import anarchy.app.ui.whenOf
import anarchy.shared.contract.Agent
import anarchy.shared.contract.Models
import anarchy.shared.contract.SkillsOverview
import anarchy.shared.generated.Art
import anarchy.shared.generated.Icons
import anarchy.shared.generated.LetterSizes
import anarchy.shared.generated.PageWords
import anarchy.shared.look.BrandMark
import anarchy.shared.look.LocalColors
import anarchy.shared.look.LocalWords
import anarchy.shared.look.brandOf
import anarchy.shared.look.pageWords
import anarchy.shared.state.PageQuestions
import anarchy.shared.state.TeamState
import anarchy.shared.things.readNumber
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Row
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.testTag
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.input.KeyboardType
import androidx.compose.ui.unit.dp

/** The voices to choose among, as web/src/lib/protocol.ts lists them. */
private val VOICES =
    listOf("eve", "mary", "vera", "charles", "alba", "caro_davy", "peter_yearsley", "bill_boerst", "marius", "javert")

/** The programs that run the models, by the names of their makers, the same in every language. */
internal val ENGINES = listOf("claude" to "Claude", "codex" to "Codex")

/** How much the limit goes up or down at a touch, in dollars. */
private const val STEP_USD = 5.0

private const val BARS = 40

/** The three ways of talking, each a manner and a length (web/src/agents/talk.ts). */
internal val TALKS =
    mapOf("short" to ("direct" to "short"), "explained" to ("close" to "complete"), "warm" to ("close" to "medium"))

internal fun talkOf(length: String): String =
    when (length) {
        "short" -> "short"
        "complete" -> "explained"
        else -> "warm"
    }

@Composable
internal fun Talk(
    pages: PageWords,
    chosen: String,
    choose: (String) -> Unit,
) {
    Say(pages.form_talk, weight = FontWeight.Medium)
    val names = listOf(pages.form_talkNames_short, pages.form_talkNames_explained, pages.form_talkNames_warm)
    Segmented(pages.form_talk, TALKS.keys.zip(names), chosen, choose)
}

@Composable
internal fun Voice(
    activity: MainActivity,
    voice: String,
    choose: (String) -> Unit,
) {
    val w = LocalWords.current
    val pages = pageWords()
    val colors = LocalColors.current
    val player = activity.graph.player
    val key = "voice:$voice"
    val playing = player.key == key && !player.paused
    val named = VOICES.map { one -> one to one.split('_').joinToString(" ") { it.replaceFirstChar(Char::uppercase) } }
    Say(pages.form_voice, weight = FontWeight.Medium)
    Row(horizontalArrangement = Arrangement.spacedBy(8.dp), verticalAlignment = Alignment.CenterVertically) {
        Pick(pages.form_voice, named, voice, Modifier.weight(1f), choose = choose)
        IconButton(
            if (playing) Icons.pause else Icons.play,
            if (playing) w.voice_pause else pages.form_hearVoice,
            { speak(activity, key, "/speak/voice/$voice", w.language) },
            size = 44.dp,
            drawn = 16.dp,
            ring = colors.outline,
        )
    }
    if (player.failed == key) Failure(w.voice_unspeakable)
    Say(pages.form_voiceCredits, size = LetterSizes.s13, color = colors.muted)
}

/** What it is doing, under the model it does it with. */
@Composable
private fun status(
    state: TeamState,
    bot: Agent,
): String {
    val w = LocalWords.current
    val pages = pageWords()
    val working =
        state.workspace
            ?.live
            .orEmpty()
            .find { it.activity.agentId == bot.id && it.activity.state == "working" }
    if (working != null) {
        val title =
            state.workspace
                ?.conversations
                ?.find { it.id == working.conversationId }
                ?.title
        return if (title == null) w.agentState["working"].orEmpty() else pages.form_workingIn(title)
    }
    return bot.freeSince?.let { pages.form_freeSince(whenOf(it)) } ?: pages.form_free
}

/** The program and the model it runs on, as web/src/agents/ModelChoice.svelte. */
@Composable
internal fun Model(
    state: TeamState,
    bot: Agent,
    engine: String,
    model: String,
    /** The folder it works in; empty: that of the project. */
    folder: String,
    chooseFolder: (String) -> Unit,
    choose: (engine: String, model: String) -> Unit,
) {
    val pages = pageWords()
    val models = state.workspace?.models ?: Models()
    val chosen = if (engine == "acp") model.substringBefore(':') else engine
    val engines = ENGINES + models.tools.map { "@${it.id}" to it.name }
    val listed = modelsOf(models, chosen, pages)
    val options = if (listed.any { it.first == model }) listed else listOf(model to model) + listed
    Card {
        Title(pages.form_model, size = LetterSizes.s15)
        EnginePick(engines, chosen, models.tools.size) { value ->
            // A model belongs to one program.
            when (value) {
                "claude" -> choose(value, models.claude.firstOrNull().orEmpty())
                "codex" -> choose(value, models.codex.firstOrNull().orEmpty())
                else -> choose("acp", "$value:")
            }
        }
        Pick(pages.form_model, options, model) { choose(engine, it) }
        // The one it has is always among them.
        val projects = state.workspace?.projects.orEmpty()
        val paths = projects.map { it.path } + listOfNotNull(folder.ifEmpty { null })
        val folders = listOf("" to pages.form_projectFolder) + paths.distinct().map { it to it }
        Pick(pages.form_folder, folders, folder, Modifier.testTag("botFolder"), lead = { Tile(Icons.folder, "field") }) {
            chooseFolder(it)
        }
        Say(status(state, bot), size = LetterSizes.s13, color = LocalColors.current.muted)
    }
}

/** The models of one program, those of the services of the person beside Codex's own. */
internal fun modelsOf(
    models: Models,
    chosen: String,
    pages: PageWords,
): List<Pair<String, String>> =
    when (chosen) {
        "claude" -> models.claude.map { it to it }
        "codex" ->
            models.codex.map { it to it } +
                models.providers.flatMap { service ->
                    service.models.map { "@${service.id}:$it" to "${service.name} · $it" }
                }
        else ->
            models.tools.filter { "@${it.id}" == chosen }.flatMap { tool ->
                listOf("$chosen:" to pages.otherTools_ownChoice) + tool.models.map { "$chosen:$it" to it }
            }
    }

/** Which program runs it, each with the mark of whose it is. */
@Composable
internal fun EnginePick(
    engines: List<Pair<String, String>>,
    chosen: String,
    /** How many tools of others there are: with more than one, there is only room for the names. */
    tools: Int,
    choose: (String) -> Unit,
) {
    Segmented(pageWords().form_engine, engines, chosen, choose, lead = { if (tools < 2) BrandMark(brandOf(it.removePrefix("@")), 18.dp) })
}

/** What it may spend in a month. An empty field means no limit. */
@Composable
internal fun Limit(
    bot: Agent,
    limit: Double?,
    model: String,
    change: (Double?) -> Unit,
) {
    val w = LocalWords.current
    val pages = pageWords()
    val colors = LocalColors.current

    fun written(value: Double?) = value?.let { if (it % 1.0 == 0.0) it.toLong().toString() else it.toString() }.orEmpty()

    fun read(text: String) = readNumber(text)?.toDouble()?.takeIf { it >= 0 }

    // Kept as typed, so that a number half written is not rewritten under the finger.
    var typed by rememberSaveable { mutableStateOf(written(limit)) }
    if (read(typed) != limit) typed = written(limit)
    Card {
        Title(pages.form_limit, size = LetterSizes.s15)
        val spent = money(pages, w.language, bot.spentUsd, bot.spentEstimated)
        Say(pages.form_used(spent), size = LetterSizes.s13, color = colors.muted)
        Row(horizontalArrangement = Arrangement.spacedBy(8.dp), verticalAlignment = Alignment.CenterVertically) {
            if (limit != null) Say("US$", size = LetterSizes.s22, weight = FontWeight.SemiBold)
            Field(
                typed,
                {
                    typed = it
                    change(read(it))
                },
                pages.form_noLimit,
                Modifier.weight(1f),
                keyboard = KeyboardType.Decimal,
            )
            IconButton(
                Icons.minus,
                pages.form_lessLimit,
                // Stepping down past the last step takes the limit away.
                { change(((limit ?: 0.0) - STEP_USD).takeIf { it > 0 }) },
                size = 44.dp,
                fill = colors.field,
                enabled = limit != null,
            )
            IconButton(Icons.plus, pages.form_moreLimit, { change((limit ?: 0.0) + STEP_USD) }, size = 44.dp, fill = colors.field)
        }
        if (limit != null) Meter((bot.spentUsd / limit).toFloat(), BARS)
        if (model.startsWith("@")) Say(pages.form_serviceCost, size = LetterSizes.s13, color = colors.muted)
    }
}

/** The skills of the team, and which of them this bot knows. */
@Composable
internal fun Skills(
    activity: MainActivity,
    state: TeamState,
    chosen: List<String>,
    change: (List<String>) -> Unit,
) {
    val pages = pageWords()
    LaunchedEffect(Unit) { activity.graph.tell { read(PageQuestions.skills) } }
    val skills = state.readAs("skills", SkillsOverview.serializer())?.skills.orEmpty()
    if (skills.isEmpty()) return
    Card {
        Title(pages.skills_title, size = LetterSizes.s15)
        skills.forEach { skill ->
            Switch(skill.name, skill.id in chosen, skill.about, lead = { Tile(skillArt(skill.icon), skill.color) }) { on ->
                change(if (on) chosen + skill.id else chosen - skill.id)
            }
        }
    }
}

/** The drawing of a skill, by the name the server keeps it by. */
internal fun skillArt(icon: String): Art =
    when (icon) {
        "flask" -> Icons.flask
        "rocket" -> Icons.rocket
        "palette" -> Icons.palette
        "book" -> Icons.bookOpen
        "terminal" -> Icons.squareTerminal
        "globe" -> Icons.globe
        "shield" -> Icons.shield
        else -> Icons.sparkle
    }
