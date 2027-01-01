// Which screen is on, and the way back through them.
package anarchy.app.screens

import anarchy.app.Graph
import anarchy.app.MainActivity
import anarchy.app.R
import anarchy.app.call.From
import anarchy.app.graph
import anarchy.app.notify.BROWSER_PLACE
import anarchy.app.ui.Button
import anarchy.app.ui.Opening
import anarchy.shared.contract.CallCommands
import anarchy.shared.contract.Wire
import anarchy.shared.link.LinkState
import anarchy.shared.link.showsTheWeb
import anarchy.shared.look.AnarchyTheme
import anarchy.shared.look.LocalColors
import anarchy.shared.look.LocalWords
import anarchy.shared.state.TeamState
import anarchy.shared.things.SettingsSection
import anarchy.shared.things.sectionAsked
import anarchy.shared.things.settingsReader
import android.graphics.Color
import android.webkit.WebView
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
import androidx.compose.runtime.movableContentOf
import androidx.compose.runtime.mutableStateListOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.saveable.Saver
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.runtime.snapshots.SnapshotStateList
import androidx.compose.runtime.toMutableStateList
import androidx.compose.ui.Alignment
import androidx.compose.ui.ExperimentalComposeUiApi
import androidx.compose.ui.Modifier
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.semantics.testTagsAsResourceId
import androidx.compose.ui.unit.dp
import kotlinx.coroutines.flow.first
import kotlinx.serialization.Serializable
import kotlinx.serialization.builtins.ListSerializer

@Serializable
sealed interface Place {
    @Serializable
    data object Home : Place

    @Serializable
    data object Chats : Place

    @Serializable
    data object Apps : Place

    @Serializable
    data object Requests : Place

    /** The way into the settings, or the `section` of them that is open. */
    @Serializable
    data class Settings(
        val section: String = "",
    ) : Place

    @Serializable
    data object NewBot : Place

    @Serializable
    data object Search : Place

    @Serializable
    data class Folder(
        val id: String,
    ) : Place

    /** The form of a new conversation, with what was already written. */
    @Serializable
    data class New(
        val draft: String = "",
    ) : Place

    @Serializable
    data object Board : Place

    /** A page opened from the apps: which app, and what of it is open. */
    @Serializable
    data class Page(
        val app: String,
        val arg: String = "",
    ) : Place

    @Serializable
    data object Agenda : Place

    /** A conversation, or one still to be begun with these bots. `seek` is a message to be shown. */
    @Serializable
    data class Chat(
        val id: String?,
        val agentIds: List<String> = emptyList(),
        /** What a widget asked to begin with: `foto`, `gasto`, `tarefa`, `lista`, `falar` or `semana`. */
        val start: String = "",
        /** A request already written in the box, for the person to send. */
        val asking: String = "",
        val seek: String? = null,
    ) : Place

    /** The call of a conversation. */
    @Serializable
    data class Call(
        val conversationId: String,
    ) : Place

    /** The browser of the bot of a conversation, which the person is called to. */
    @Serializable
    data class Browser(
        val conversationId: String,
    ) : Place

    /** Where the meeting of a group is marked. */
    @Serializable
    data class Meeting(
        val conversationId: String,
    ) : Place
}

private val PLACES = ListSerializer(Place.serializer())

private val WAY =
    Saver<Way, String>(
        save = { it.written() },
        restore = { Way(Wire.decodeFromString(PLACES, it).toMutableStateList()) },
    )

/** The screens one is in, the last on top. The tabs take the place of all of them. */
class Way(
    private val stack: SnapshotStateList<Place>,
    /** Of the list that stays beside the conversation: what it opens takes the place of the one shown. */
    private val beside: Boolean = false,
) {
    /** As it is kept for the screen made again, also after the process ended. */
    fun written(): String = Wire.encodeToString(PLACES, stack.toList())

    val here get() = stack.last()
    val canGoBack get() = stack.size > 1

    fun go(place: Place) {
        if (here == place) return
        val over = here
        val swaps =
            (place is Place.Chat && over is Place.Chat) ||
                (place is Place.Settings && over is Place.Settings && over.section.isNotEmpty())
        if (beside && swaps) replace(place) else stack.add(place)
    }

    fun beside() = Way(stack, beside = true)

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
fun Root(
    activity: MainActivity,
    cold: Boolean,
) {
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
                    when (val link = state.link) {
                        LinkState.SignedOut -> Entrance(activity, expired = true)
                        LinkState.AppTooOld -> AppOld(activity)
                        is LinkState.ServerTooOld -> ServerOld(activity, link.name, state)
                        else -> {
                            Inside(activity, state)
                            if (!graph.locked) {
                                Arrivals(activity, state)
                                CopyAsk(activity, state)
                            }
                        }
                    }
                }
                if (graph.locked) Locked(activity)
            }
            var opening by remember { mutableStateOf(cold) }
            if (opening) Opening({ graph.firstScreen() }) { opening = false }
        }
        // The window had the logo until the app drew: from here on it is only its colour.
        LaunchedEffect(Unit) { activity.window.setBackgroundDrawableResource(R.color.first_window) }
    }
}

/** Waits for the first screen to have what it shows. */
private suspend fun Graph.firstScreen() {
    session?.state?.first { it.workspace != null || it.link != LinkState.Connecting }
}

/** The screens an address leads to, over the first one: a section of the settings is over their way in. */
private fun placesOf(
    address: String,
    state: TeamState,
): List<Place> {
    val parts = address.removePrefix("#/").split('/')
    if (parts.first() == "configuracoes") {
        val section = parts.getOrNull(1)?.let { sectionAsked(it, state.settingsReader()) }
        return listOf(Place.Settings()) + listOfNotNull(section?.let(::settingsPlace))
    }
    val place =
        when (parts.first()) {
            "conversa", "navegador" -> Place.Chat(parts[1])
            "ligacao" -> Place.Call(parts[1])
            "nova" -> if (parts.size == 1) Place.New() else Place.Chat(null, listOf(parts[1]), parts.getOrElse(2) { "" })
            "pedidos" -> Place.Requests
            "novo-bot" -> Place.NewBot
            "rotinas" -> Place.Page("rotinas")
            "quadro" -> Place.Board
            "uso" -> Place.Page("uso")
            "prontos" -> Place.Page("prontos")
            else -> null
        }
    return listOfNotNull(place)
}

@Composable
fun Inside(
    activity: MainActivity,
    state: TeamState,
) {
    val way = rememberSaveable(saver = WAY) { Way(mutableStateListOf(Place.Home)) }
    val asked = activity.asked
    // Whether what is asked came with the start, when there is nowhere the person was.
    val starting = remember { booleanArrayOf(activity.asked != null) }
    // Who may see a section is only known once the server told who is in.
    val waits = asked?.startsWith("#/configuracoes/") == true && state.workspace == null
    LaunchedEffect(asked, waits) {
        if (waits) return@LaunchedEffect
        val cold = starting[0]
        starting[0] = false
        if (asked == null) return@LaunchedEffect
        val browser = asked.startsWith(BROWSER_PLACE)
        if (browser && showsTheWeb(WebView.getCurrentWebViewPackage()?.versionName)) {
            val session = activity.graph.session ?: return@LaunchedEffect
            val id = asked.removePrefix(BROWSER_PLACE)
            if (!showBrowser(activity.graph, session, way, id, cold)) return@LaunchedEffect
        } else {
            way.tab(Place.Home)
            // The box of the first screen listens.
            if (asked.endsWith("/falar")) activity.talking = true
            placesOf(asked, state).forEach(way::go)
            // On a webview too old for the web, the browser of the phone opens it, over its conversation.
            val server = activity.graph.session?.server
            if (browser && server != null) open(activity, "${server.origin}/$asked")
        }
        activity.asked = null
    }
    BackHandler(way.canGoBack) { way.back() }
    val graph = activity.graph
    val linking = graph.linking
    // After the system closed the app during a sign-in, the person comes back to the page they left.
    LaunchedEffect(Unit) {
        val left = linking.opened ?: return@LaunchedEffect
        // Where the person was is still here when only the screen was made again.
        if (way.canGoBack) return@LaunchedEffect
        way.tab(Place.Apps)
        way.go(if (left.conversation.isEmpty()) Place.Page("prontos") else Place.Chat(left.conversation))
    }
    val returned = activity.signedIn
    LaunchedEffect(returned) {
        if (returned == null) return@LaunchedEffect
        linking.finish(activity, returned)
        activity.signedIn = null
    }
    // Not over the lock: its window would cover it.
    linking.opened?.takeIf { !graph.locked }?.let { ServiceSheet(activity, state, way, it) }
    val call = graph.call
    val answer = rememberCaller(activity) { way.go(Place.Call(it)) }
    // "Ligar" of a widget: the call of the latest talk with that bot, once it is known whether the
    // server is there. A bot never spoken to has no conversation to call in yet, so it is opened.
    val dialing = graph.dialing
    val reaching = state.link != LinkState.Online && state.link !is LinkState.Offline
    LaunchedEffect(dialing, reaching, state.workspace == null) {
        val bot = dialing ?: return@LaunchedEffect
        val conversations = state.workspace?.conversations
        if (reaching || conversations == null) return@LaunchedEffect
        graph.dialing = null
        way.tab(Place.Home)
        val talk = conversations.filter { it.agentIds == listOf(bot) }.maxByOrNull { it.updatedAt }
        if (talk == null) {
            way.go(Place.Chat(null, listOf(bot)))
        } else {
            answer(talk.id, bot, From.New)
        }
    }
    // Who rings takes the screen until the person says, as long as the server rings.
    val ringing = state.phone.ringing
    val held = call?.view?.collectAsState()?.value
    if (ringing != null && (call == null || held?.ringing == true)) {
        RingingScreen(
            activity,
            state,
            ringing,
            { answer(ringing.conversationId, ringing.agentId, From.Ring(ringing.id, answered = true)) },
            { call?.hangUp() ?: graph.tell { ask(CallCommands.decline(ringing.id)) } },
        )
        return
    }
    val list = remember { way.beside() }
    // Moved, not made again, so that folding or turning the phone keeps what was written and where one was.
    val contacts = remember { movableContentOf<TeamState, Way> { of, by -> ChatsScreen(activity, of, by) } }
    val talk = remember { movableContentOf<TeamState, Place.Chat> { of, place -> ChatScreen(activity, of, way, place) } }
    val wide = twoColumns()
    Column(Modifier.fillMaxSize()) {
        // A column: a screen puts its header and what is under it one after the other.
        Column(Modifier.weight(1f)) {
            val here = way.here
            if (wide && (here == Place.Chats || here is Place.Chat)) {
                TwoColumns(activity, { contacts(state, list) }) { if (here is Place.Chat) talk(state, here) }
            } else if (wide && here is Place.Settings) {
                // As on a wide screen of the web: the sections stay beside the one that is open.
                val shown = here.section.ifEmpty { SettingsSection.PERFIL.key }
                TwoColumns(activity, { SettingsScreen(activity, state, list, "") }) {
                    SettingsScreen(activity, state, way, shown, tabs = false)
                }
            } else {
                when (val place = here) {
                    Place.Home -> HomeScreen(activity, state, way)
                    Place.Chats -> contacts(state, way)
                    Place.Apps -> AppsScreen(activity, state, way)
                    Place.Requests -> RequestsScreen(activity, state, way)
                    is Place.Settings -> SettingsScreen(activity, state, way, place.section)
                    Place.NewBot -> NewBotScreen(activity, state, way)
                    Place.Search -> SearchScreen(activity, state, way)
                    is Place.Folder -> FolderScreen(activity, state, way, place.id)
                    is Place.New -> NewTalkScreen(activity, state, way, place)
                    Place.Board -> BoardScreen(activity, state, way)
                    Place.Agenda -> AgendaScreen(activity, state, way)
                    is Place.Chat -> talk(state, place)
                    is Place.Call -> CallPlace(activity, state, way, place.conversationId)
                    is Place.Browser -> BotBrowser(activity, state, place.conversationId) { if (way.here == place) way.back() }
                    is Place.Meeting -> MeetingScreen(activity, state, way, place.conversationId)
                    is Place.Page -> PageScreen(activity, state, way, place)
                }
            }
        }
        RestartNews(activity, state, Modifier.padding(horizontal = 12.dp, vertical = 8.dp))
        // The call that goes on follows the person through the other screens.
        if (way.here !is Place.Call && way.here !is Place.Chat) {
            OnCall(activity, state, way, Modifier.padding(horizontal = 12.dp, vertical = 8.dp))
        }
    }
    val removal = state.workspace?.removal
    if (removal != null && !graph.locked) RemovalSheet(activity, state, removal)
    // It waits while the bot it needs is being made.
    val shared = activity.shared
    if (shared != null && way.here != Place.NewBot && !graph.locked) {
        // Who only reads here cannot send anything, as in the web.
        if (state.watches) activity.shared = null else ShareSheet(activity, state, way, shared)
    }
}

/** The pill of the call that goes on here, or else of the one the person has on another device. */
@Composable
fun OnCall(
    activity: MainActivity,
    state: TeamState,
    way: Way,
    modifier: Modifier = Modifier,
) {
    val call = activity.graph.call
    val answer = rememberCaller(activity) { way.go(Place.Call(it)) }
    val ongoing = state.phone.ongoing
    if (call != null) {
        CallBar(state, call, { way.go(Place.Call(call.conversationId)) }, modifier)
    } else if (ongoing != null && !state.watches) {
        Elsewhere(state, ongoing, {
            answer(ongoing.conversationId, ongoing.agentId, From.Elsewhere(ongoing.id, ongoing.since))
        }, modifier)
    }
}

/** The screen of the call, while there is one; else why it could not be made, or the way out. */
@Composable
private fun CallPlace(
    activity: MainActivity,
    state: TeamState,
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
            if (problem.second == w.app_carDenied) Refused(problem.second) else Failure(problem.second)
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
