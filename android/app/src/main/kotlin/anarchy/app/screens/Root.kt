// Which screen is on, and the way back through them.
package anarchy.app.screens

import anarchy.app.MainActivity
import anarchy.app.call.From
import anarchy.app.graph
import anarchy.app.ui.Button
import anarchy.shared.contract.CallCommands
import anarchy.shared.link.LinkState
import anarchy.shared.look.AnarchyTheme
import anarchy.shared.look.LocalColors
import anarchy.shared.look.LocalWords
import android.graphics.Color
import androidx.activity.SystemBarStyle
import androidx.activity.compose.BackHandler
import androidx.activity.enableEdgeToEdge
import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.imePadding
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.safeDrawingPadding
import androidx.compose.runtime.Composable
import androidx.compose.runtime.DisposableEffect
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.collectAsState
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateListOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.snapshots.SnapshotStateList
import androidx.compose.ui.Alignment
import androidx.compose.ui.ExperimentalComposeUiApi
import androidx.compose.ui.Modifier
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.semantics.testTagsAsResourceId
import androidx.compose.ui.unit.dp

sealed interface Place {
    data object Home : Place

    data object Chats : Place

    data object Apps : Place

    data object Requests : Place

    data object Settings : Place

    data object NewBot : Place

    /** A conversation, or one still to be begun with these bots. */
    data class Chat(
        val id: String?,
        val agentIds: List<String> = emptyList(),
    ) : Place

    /** The call of a conversation. */
    data class Call(
        val conversationId: String,
    ) : Place

    /** Where the meeting of a group is marked. */
    data class Meeting(
        val conversationId: String,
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

    /** Leaves a screen of a conversation for the conversation, without it twice on the way back. */
    fun toChat(conversationId: String) {
        val before = stack.getOrNull(stack.lastIndex - 1)
        if (before is Place.Chat && before.id == conversationId) back() else replace(Place.Chat(conversationId))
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
                val state by session.state.collectAsState()
                if (state.link == LinkState.SignedOut) {
                    Entrance(activity, expired = true)
                } else {
                    Inside(activity, state)
                }
            }
        }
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
        val address = asked.removePrefix("#/")
        val id = address.substringAfter('/', "")
        if (id.isNotEmpty()) way.go(if (address.startsWith("ligacao/")) Place.Call(id) else Place.Chat(id))
        activity.asked = null
    }
    BackHandler(way.canGoBack) { way.back() }
    val graph = activity.graph
    val call = graph.call
    val answer = rememberCaller(activity) { way.go(Place.Call(it)) }
    // Who rings takes the screen until the person says, as long as the server rings.
    val ringing = state.phone.ringing
    val held = call?.view?.collectAsState()?.value
    if (ringing != null && (call == null || held?.ringing == true)) {
        RingingScreen(
            activity,
            state,
            ringing,
            { answer(ringing.conversationId, ringing.agentId, From.Ring(ringing.id, answered = true)) },
            { call?.hangUp() ?: graph.tell { order(CallCommands.decline(ringing.id)) } },
        )
        return
    }
    val place = way.here
    Column(Modifier.fillMaxSize()) {
        // A column: a screen puts its header and what is under it one after the other.
        Column(Modifier.weight(1f)) {
            when (place) {
                Place.Home -> HomeScreen(activity, state, way)
                Place.Chats -> ChatsScreen(activity, state, way)
                Place.Apps -> AppsScreen(state, way)
                Place.Requests -> RequestsScreen(activity, state, way)
                Place.Settings -> SettingsScreen(activity, way)
                Place.NewBot -> NewBotScreen(activity, state, way)
                is Place.Chat -> ChatScreen(activity, state, way, place)
                is Place.Call -> CallPlace(activity, state, way, place.conversationId)
                is Place.Meeting -> MeetingScreen(activity, state, way, place.conversationId)
            }
        }
        // The call that goes on follows the person through the other screens.
        if (place !is Place.Call && place !is Place.Chat) {
            OnCall(activity, state, way, Modifier.padding(horizontal = 12.dp, vertical = 8.dp))
        }
    }
}

/** The pill of the call that goes on here, or else of the one the person has on another device. */
@Composable
fun OnCall(
    activity: MainActivity,
    state: anarchy.shared.state.TeamState,
    way: Way,
    modifier: Modifier = Modifier,
) {
    val call = activity.graph.call
    val answer = rememberCaller(activity) { way.go(Place.Call(it)) }
    val ongoing = state.phone.ongoing
    if (call != null) {
        CallBar(state, call, { way.go(Place.Call(call.conversationId)) }, modifier)
    } else if (ongoing != null && state.participates) {
        Elsewhere(state, ongoing, {
            answer(ongoing.conversationId, ongoing.agentId, From.Elsewhere(ongoing.id, ongoing.since))
        }, modifier)
    }
}

/** The screen of the call, while there is one; else why it could not be made, or the way out. */
@Composable
private fun CallPlace(
    activity: MainActivity,
    state: anarchy.shared.state.TeamState,
    way: Way,
    conversationId: String,
) {
    val w = LocalWords.current
    val graph = activity.graph
    val call = graph.call?.takeIf { it.conversationId == conversationId }
    val problem = graph.callProblem?.takeIf { it.first == conversationId }
    KeepOut(activity, state, conversationId)
    DisposableEffect(conversationId) {
        graph.tell {
            open(conversationId)
            watching(conversationId)
        }
        onDispose { graph.tell { watching(null) } }
    }
    if (problem != null) {
        Column(
            Modifier.fillMaxSize().padding(32.dp),
            Arrangement.spacedBy(12.dp, Alignment.CenterVertically),
            Alignment.CenterHorizontally,
        ) {
            Failure(problem.second)
            Button(w.back, {
                graph.callProblem = null
                way.toChat(conversationId)
            })
        }
    } else if (call != null) {
        CallScreen(activity, state, call, { way.toChat(conversationId) })
    } else {
        // It ended. A notice may have led elsewhere since, while the screen was not drawn.
        LaunchedEffect(Unit) { if (way.here == Place.Call(conversationId)) way.toChat(conversationId) }
    }
}
