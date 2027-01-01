// The pages opened from the apps: which one is on, and what they share.
package anarchy.app.screens

import anarchy.app.MainActivity
import anarchy.app.graph
import anarchy.app.ui.IconButton
import anarchy.app.ui.Say
import anarchy.shared.contract.Agent
import anarchy.shared.generated.Icons
import anarchy.shared.generated.LetterSizes
import anarchy.shared.look.BotFace
import anarchy.shared.look.LocalColors
import anarchy.shared.look.LocalWords
import anarchy.shared.look.named
import anarchy.shared.state.TeamState
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ColumnScope
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.LazyListScope
import androidx.compose.runtime.Composable
import androidx.compose.runtime.DisposableEffect
import androidx.compose.runtime.rememberUpdatedState
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.testTag
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp

/** What the address of a form begins with that is for a new one, with which ready one after it. */
internal const val NEW_ONE = "new"

@Composable
fun PageScreen(
    activity: MainActivity,
    state: TeamState,
    way: Way,
    place: Place.Page,
) {
    when (place.app) {
        "listas" -> if (place.arg.isEmpty()) ListsScreen(activity, state, way) else ListScreen(activity, state, way, place.arg)
        "dinheiro" -> MoneyScreen(activity, state, way)
        "saude" -> HealthScreen(activity, state, way)
        "sobre" -> AboutScreen(activity, state, way)
        "arquivos" -> FilesScreen(activity, state, way)
        "email" -> if (place.arg.isEmpty()) MailScreen(activity, state, way) else LetterScreen(activity, state, way, place.arg)
        "rotinas" -> if (place.arg.isEmpty()) RoutinesScreen(activity, state, way) else RoutineScreen(activity, state, way, place.arg)
        "automacoes" ->
            if (place.arg.isEmpty()) AutomationsScreen(activity, state, way) else AutomationScreen(activity, state, way, place.arg)
        "fluxos" -> if (place.arg.isEmpty()) FlowsScreen(activity, state, way) else FlowScreen(activity, state, way, place.arg)
        "uso" -> UsageScreen(activity, state, way)
        "prontos" -> ShopScreen(activity, state, way, place.arg)
        "limites" -> LimitsScreen(activity, state, way)
        "pessoas" -> PeopleScreen(activity, state, way)
        "agentes" -> if (place.arg.isEmpty()) BotsScreen(activity, state, way) else BotScreen(activity, state, way, place.arg)
        else -> way.back()
    }
}

/** A page of an app: its title, then, under the line of no network and what was refused, one list. */
@Composable
fun PageList(
    activity: MainActivity,
    state: TeamState,
    way: Way,
    app: String,
    tag: String,
    actions: @Composable () -> Unit = {},
    spacing: Int = 8,
    content: LazyListScope.() -> Unit,
) {
    val w = LocalWords.current
    Section(w.apps[app].orEmpty(), way, state, actions) { Listing(activity, state, tag, spacing, content) }
}

/** What scrolls under the title of a page: the line of no network, what was refused, then `content`. */
@Composable
fun ColumnScope.Listing(
    activity: MainActivity,
    state: TeamState,
    tag: String,
    spacing: Int,
    content: LazyListScope.() -> Unit,
) {
    val w = LocalWords.current
    LazyColumn(
        Modifier
            .fillMaxWidth()
            .weight(1f)
            .padding(horizontal = 16.dp)
            .testTag(tag),
        verticalArrangement = Arrangement.spacedBy(spacing.dp),
    ) {
        item { Line(state) { activity.graph.tell { retryNow() } } }
        item { Failure(state.denied?.let { w.refusal[it] ?: it }.orEmpty()) }
        content()
    }
}

/** The round button that adds to a page. */
@Composable
fun AddButton(
    label: String,
    tag: String,
    add: () -> Unit,
) {
    val colors = LocalColors.current
    IconButton(Icons.plus, label, add, Modifier.testTag(tag), size = 44.dp, fill = colors.strong, ink = colors.onStrong)
}

/** The small word over a part of a page. */
@Composable
fun Heading(text: String) = Say(text, size = LetterSizes.s13, color = LocalColors.current.muted, weight = FontWeight.Medium)

/** A screen with values, documents or health on it stays out of screenshots and of the recent apps. */
@Composable
fun Secret(activity: MainActivity) {
    val held = rememberUpdatedState(activity)
    DisposableEffect(Unit) {
        held.value.secret(true)
        onDispose { held.value.secret(false) }
    }
}

/** A new conversation with the main bot, the request written and the camera open when `start` says so. */
fun askHelper(
    state: TeamState,
    way: Way,
    start: String,
    asking: String = "",
) {
    val helper = state.bots.firstOrNull()
    way.go(if (helper == null) Place.New() else Place.Chat(null, listOf(helper.id), start, asking))
}

/** The face of a bot and, beside it, what is said of something of its own. */
@Composable
fun Faced(
    bot: Agent,
    size: Dp,
    modifier: Modifier = Modifier,
    after: @Composable () -> Unit = {},
    said: @Composable ColumnScope.() -> Unit,
) = Row(modifier.fillMaxWidth(), Arrangement.spacedBy(12.dp), Alignment.CenterVertically) {
    BotFace(bot.shape, LocalColors.current.named(bot.color), size = size)
    Column(Modifier.weight(1f), content = said)
    after()
}
