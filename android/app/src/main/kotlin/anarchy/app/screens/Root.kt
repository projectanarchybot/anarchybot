// Which screen is on, and the way back through them.
package anarchy.app.screens

import anarchy.app.MainActivity
import anarchy.app.graph
import anarchy.shared.link.LinkState
import anarchy.shared.look.AnarchyTheme
import anarchy.shared.look.LocalColors
import android.graphics.Color
import androidx.activity.SystemBarStyle
import androidx.activity.compose.BackHandler
import androidx.activity.enableEdgeToEdge
import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.imePadding
import androidx.compose.foundation.layout.safeDrawingPadding
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.collectAsState
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateListOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.snapshots.SnapshotStateList
import androidx.compose.ui.ExperimentalComposeUiApi
import androidx.compose.ui.Modifier
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.semantics.testTagsAsResourceId

sealed interface Place {
    data object Home : Place

    data object Chats : Place

    data object Apps : Place

    data object Requests : Place

    data object Settings : Place

    data object NewBot : Place

    data object Search : Place

    data class Folder(
        val id: String,
    ) : Place

    /** The form of a new conversation, with what was already written. */
    data class New(
        val draft: String = "",
    ) : Place

    data object Board : Place

    /** A page opened from the apps: which app, and what of it is open. */
    data class Page(
        val app: String,
        val arg: String = "",
    ) : Place

    data object Agenda : Place

    /** A conversation, or one still to be begun with these bots. `seek` is a message to be shown. */
    data class Chat(
        val id: String?,
        val agentIds: List<String> = emptyList(),
        /** What a widget asked to begin with: `foto`, `gasto`, `tarefa` or `lista`. */
        val start: String = "",
        val seek: String? = null,
    ) : Place
}

/** The screens one is in, the last on top. The tabs take the place of all of them. */
class Way(
    private val stack: SnapshotStateList<Place>,
) {
    val here get() = stack.last()
    val canGoBack get() = stack.size > 1

    fun go(place: Place) {
        if (here != place) stack.add(place)
    }

    fun back() {
        if (canGoBack) stack.removeAt(stack.lastIndex)
    }

    fun tab(place: Place) {
        stack.clear()
        stack.add(Place.Home)
        if (place != Place.Home) stack.add(place)
    }

    /** A conversation just begun is now one like the others. */
    fun replace(place: Place) {
        stack[stack.lastIndex] = place
    }
}

@OptIn(ExperimentalComposeUiApi::class)
@Composable
fun Root(activity: MainActivity) {
    val graph = activity.graph
    val choices = graph.choices
    AnarchyTheme(choices.theme, graph.words()) {
        val colors = LocalColors.current
        val dark = colors.ink.red > colors.window.red
        LaunchedEffect(dark) {
            val bars = if (dark) SystemBarStyle.dark(Color.TRANSPARENT) else SystemBarStyle.light(Color.TRANSPARENT, Color.TRANSPARENT)
            activity.enableEdgeToEdge(bars, bars)
        }
        Box(Modifier.fillMaxSize().background(colors.window).semantics { testTagsAsResourceId = true }) {
            Column(Modifier.fillMaxSize().safeDrawingPadding().imePadding()) {
                val session = graph.session
                if (session == null) {
                    Entrance(activity, expired = false)
                    return@Column
                }
                // What was on screen stays under the lock; before a first opening nothing is drawn.
                val opened = remember { booleanArrayOf(false) }
                if (!graph.locked) opened[0] = true
                if (opened[0]) {
                    val state by session.state.collectAsState()
                    if (state.link == LinkState.SignedOut) {
                        Entrance(activity, expired = true)
                    } else {
                        Inside(activity, state)
                    }
                }
                if (graph.locked) Locked(activity)
            }
        }
    }
}

/** The screen an address leads to, over the first one. */
private fun placeOf(address: String): Place? {
    val parts = address.removePrefix("#/").split('/')
    return when (parts.first()) {
        "conversa" -> Place.Chat(parts[1])
        "nova" -> if (parts.size == 1) Place.New() else Place.Chat(null, listOf(parts[1]), parts.getOrElse(2) { "" })
        "pedidos" -> Place.Requests
        "novo-bot" -> Place.NewBot
        else -> null
    }
}

@Composable
fun Inside(
    activity: MainActivity,
    state: anarchy.shared.state.TeamState,
) {
    val way = remember { Way(mutableStateListOf(Place.Home)) }
    val asked = activity.asked
    LaunchedEffect(asked) {
        if (asked == null) return@LaunchedEffect
        way.tab(Place.Home)
        // The box of the first screen listens.
        if (asked == "#/falar") activity.talking = true
        placeOf(asked)?.let(way::go)
        activity.asked = null
    }
    BackHandler(way.canGoBack) { way.back() }
    when (val place = way.here) {
        Place.Home -> HomeScreen(activity, state, way)
        Place.Chats -> ChatsScreen(activity, state, way)
        Place.Apps -> AppsScreen(activity, state, way)
        Place.Requests -> RequestsScreen(activity, state, way)
        Place.Settings -> SettingsScreen(activity, way)
        Place.NewBot -> NewBotScreen(activity, state, way)
        Place.Search -> SearchScreen(activity, state, way)
        is Place.Folder -> FolderScreen(activity, state, way, place.id)
        is Place.New -> NewTalkScreen(activity, state, way, place)
        Place.Board -> BoardScreen(activity, state, way)
        Place.Agenda -> AgendaScreen(activity, state, way)
        is Place.Chat -> ChatScreen(activity, state, way, place)
        is Place.Page -> PageScreen(activity, state, way, place)
    }
    // It waits while the bot it needs is being made.
    val shared = activity.shared
    if (shared != null && way.here != Place.NewBot && !activity.graph.locked) {
        // Who only reads here cannot send anything, as in the web.
        if (state.watches) activity.shared = null else ShareSheet(activity, state, way, shared)
    }
}
