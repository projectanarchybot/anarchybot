// The one thing that lives as long as the process: the server the app is in and what it knows of it.
package anarchy.app

import anarchy.app.alarms.Alarms
import anarchy.app.call.LiveCall
import anarchy.app.call.rings
import anarchy.app.car.Library
import anarchy.app.car.Templates
import anarchy.app.notify.Heard
import anarchy.app.notify.Notices
import anarchy.app.notify.noticeOf
import anarchy.app.screens.backgroundFolder
import anarchy.app.screens.Linking
import anarchy.app.screens.Opened
import anarchy.app.screens.SIGN_IN_MS
import anarchy.app.update.Updating
import anarchy.app.update.isNewer
import anarchy.app.wear.Watch
import anarchy.app.widgets.Shelf
import anarchy.app.widgets.follow
import anarchy.app.widgets.redraw
import anarchy.shared.contract.Commands
import anarchy.shared.link.Hears
import anarchy.shared.link.LinkState
import anarchy.shared.link.Server
import anarchy.shared.state.Joined
import anarchy.shared.state.Session
import anarchy.shared.voice.Ear
import anarchy.shared.voice.Player
import anarchy.shared.voice.microphone
import android.app.Application
import android.app.UiModeManager
import android.content.Context
import android.content.res.Configuration
import android.net.Uri
import android.os.Build
import android.os.SystemClock
import androidx.car.app.connection.CarConnection
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import androidx.core.content.edit
import kotlinx.coroutines.Job
import kotlinx.coroutines.flow.distinctUntilChanged
import kotlinx.coroutines.flow.first
import kotlinx.coroutines.flow.map
import kotlinx.coroutines.launch
import java.util.Locale

private const val GRACE_MS = 30_000L

/** The server lists this device by it (crates/server/src/access.rs). */
val DEVICE = "anarchy-android (Android ${Build.VERSION.RELEASE})"

class App :
    Application(),
    Hears {
    lateinit var graph: Graph
        private set

    override fun onCreate() {
        super.onCreate()
        graph = Graph(this)
        graph.follow()
        Notices.channels(this, graph.words())
    }

    /** Light or dark, the language and the size of the letters: the widgets are pictures of them. */
    override fun onConfigurationChanged(newConfig: Configuration) {
        super.onConfigurationChanged(newConfig)
        graph.scope.launch { redraw(this@App) }
    }

    override fun heard(
        path: String,
        data: ByteArray,
    ) = Watch.heard(this, path, data)
}

val Context.graph: Graph get() = (applicationContext as App).graph

/** What the person chose on this device, apart from the entry. */
class Choices(
    private val context: Context,
) {
    private val kept = context.getSharedPreferences("choices", Context.MODE_PRIVATE)

    var theme by mutableStateOf(kept.getString("theme", "system").orEmpty())
        private set
    var language by mutableStateOf(kept.getString("language", null))
        private set
    var keepOpen by mutableStateOf(kept.getBoolean("keepOpen", false))
        private set
    var notices by mutableStateOf(kept.getBoolean("notices", false))
        private set
    var carTrial by mutableStateOf(kept.getBoolean("carTrial", false))
        private set
    var lock by mutableStateOf(kept.getBoolean("lock", false))
        private set

    /** Told when the theme or the language changes. */
    var onLook: () -> Unit = {}

    init {
        if (theme != "system") night()
    }

    fun theme(value: String) {
        theme = value
        kept.edit { putString("theme", value) }
        night()
        onLook()
    }

    /** The system draws its opening before the app runs, so it is told beforehand which of the two to draw. */
    private fun night() {
        if (Build.VERSION.SDK_INT < Build.VERSION_CODES.S) return
        val mode =
            when (theme) {
                "light" -> UiModeManager.MODE_NIGHT_NO
                "dark" -> UiModeManager.MODE_NIGHT_YES
                else -> UiModeManager.MODE_NIGHT_AUTO
            }
        context.getSystemService(UiModeManager::class.java).setApplicationNightMode(mode)
    }

    fun language(value: String) {
        language = value
        kept.edit { putString("language", value) }
        onLook()
    }

    fun keepOpen(value: Boolean) {
        keepOpen = value
        kept.edit { putBoolean("keepOpen", value) }
    }

    fun carTrial(value: Boolean) {
        carTrial = value
        kept.edit { putBoolean("carTrial", value) }
    }

    fun lock(value: Boolean) {
        lock = value
        kept.edit { putBoolean("lock", value) }
    }

    fun notices(value: Boolean) {
        notices = value
        kept.edit { putBoolean("notices", value) }
    }

    /**
     * The service whose sign-in is under way in the browser, so that the person comes back to its page even
     * when the system closed the app meanwhile. Only which page, never an address nor a key.
     */
    fun signing(): Opened? {
        val since = kept.getLong("signingSince", 0)
        val key = kept.getString("signing", null)?.takeIf { System.currentTimeMillis() - since < SIGN_IN_MS }
        return key?.let { Opened(it, kept.getString("signingIn", "").orEmpty()) }
    }

    fun signing(opened: Opened?) =
        kept.edit {
            putString("signing", opened?.key)
            putString("signingIn", opened?.conversation)
            putLong("signingSince", System.currentTimeMillis())
        }

    /** The last time the server was out that was read here. */
    var outRead by mutableStateOf(kept.getLong("outRead", 0))
        private set

    fun outRead(at: Long) {
        outRead = at
        kept.edit { putLong("outRead", at) }
    }

    /** The folders of bots this device keeps closed. */
    var shut by mutableStateOf(kept.getStringSet("shut", emptySet()).orEmpty().toSet())
        private set

    fun shut(
        folderId: String,
        value: Boolean,
    ) {
        shut = if (value) shut + folderId else shut - folderId
        kept.edit { putStringSet("shut", shut) }
    }

    /** The widgets a bot proposed, by the message, that were answered on this device. */
    var answered by mutableStateOf(kept.getStringSet("answered", emptySet()).orEmpty().toSet())
        private set

    fun answered(messageId: String) {
        answered = answered + messageId
        kept.edit { putStringSet("answered", answered) }
    }

    /** The calendars this device does not show. */
    var unshown by mutableStateOf(kept.getStringSet("unshown", emptySet()).orEmpty().toSet())
        private set

    fun show(
        calendarId: String,
        value: Boolean,
    ) {
        unshown = if (value) unshown - calendarId else unshown + calendarId
        kept.edit { putStringSet("unshown", unshown) }
    }
}

class Graph(
    private val context: Context,
) : Joined(context, DEVICE, "Android phone") {
    val choices = Choices(context)
    val linking = Linking(choices)
    val shelf = Shelf(context)
    val updating = Updating(context, scope)
    val heard = Heard(context, this)
    private var following: Job? = null

    /** Whether no screen of the app was shown since it started: only then does it open out of the logo. */
    var cold = true

    /** What sounds, whichever screen asked for it. */
    val player = Player()

    /** The one call of this device, while there is one: as the web keeps one in a tab. */
    var call by mutableStateOf<LiveCall?>(null)

    /** The bot a widget asked to call, until a screen calls them. */
    var dialing by mutableStateOf<String?>(null)

    /** Where the voice of the person comes from. A test speaks for itself. */
    var ears: () -> Ear = ::microphone

    /** The conversation whose call could not be made and why, until the person has seen it. */
    var callProblem by mutableStateOf<Pair<String, String>?>(null)

    private var watching: Job? = null

    /** The requests that waited when the app came to be seen, as the server then told. */
    @Volatile private var known: Set<String>? = null

    /** Whether the phone is showing on a car. A test says so for itself. */
    var driving: () -> Boolean = { onACar(context) }

    /** Off only while a test takes pictures of the screens. */
    var guarded = true

    /** Whether the screen is closed until the person shows who they are. */
    var locked by mutableStateOf(choices.lock)
        private set

    private var leftAt = 0L

    /** Screens of the app in front: "Falar" of the assistant may open over the app itself. */
    private var screens = 0

    /**
     * How long one may be away without being asked again, so that choosing a file or taking a picture
     * is not leaving. Shortened only by the tests.
     */
    var grace = GRACE_MS

    fun unlock() {
        leftAt = 0L
        locked = false
    }

    init {
        restore()
    }

    override fun language(): String = choices.language ?: Locale.getDefault().toLanguageTag()

    override fun open(server: Server): Session {
        val made = super.open(server)
        made.onLook = { setting, value ->
            when (setting) {
                "theme" -> choices.theme(value)
                "language" -> choices.language(value)
            }
        }
        rings(context, scope, made)
        made.onAlarm = { ask ->
            val done = Alarms.answer(context, words(), ask)
            made.ask(Commands.alarmDone(ask.id, done.problem, done.alarms))
        }
        choices.onLook = { scope.launch { made.device(choices.theme, spoken()) } }
        choices.onLook()
        watchVersion(made)
        return made
    }

    /** A server that came back newer than this app may have a newer one of it. */
    private fun watchVersion(made: Session) =
        scope.launch {
            made.state
                .map { it.serverVersion }
                .distinctUntilChanged()
                .collect { if (it != null && isNewer(it, updating.mine)) updating.look(made) }
        }

    fun callFailed(conversationId: String) {
        callProblem = conversationId to words().call_failed
    }

    fun carTrial(on: Boolean) {
        choices.carTrial(on)
        Templates.offer(context, on)
    }

    /** The widgets follow the session from the moment the app can be asked for this graph. */
    fun follow() {
        following?.cancel()
        following = session?.let { scope.follow(context, it) }
    }

    fun onScreen() {
        screens++
        watching?.cancel()
        if (choices.lock && leftAt != 0L && SystemClock.elapsedRealtime() - leftAt >= grace) locked = true
        visible = true
        known = null
        heard.send()
        val now = session ?: return
        watching =
            scope.launch {
                val fresh = now.state.first { it.link == LinkState.Online && it.workspace != null }
                known =
                    fresh.workspace
                        ?.requests
                        .orEmpty()
                        .map { it.approval.id }
                        .toSet()
            }
    }

    /** What came in while the app was seen and was not answered is told as the app leaves the screen. */
    fun offScreen() {
        screens--
        if (screens > 0) return
        visible = false
        leftAt = SystemClock.elapsedRealtime()
        player.stop()
        watching?.cancel()
        val before = known ?: return
        val state = session?.state?.value ?: return
        if (!choices.notices && !choices.keepOpen) return
        val words = words()
        state.workspace
            ?.requests
            .orEmpty()
            .filter { it.approval.id !in before }
            .forEach { Notices.show(context, words, noticeOf(it, state.agent(it.agentId).name, words)) }
    }

    override fun enter(server: Server) {
        super.enter(server)
        follow()
    }

    override fun moved(server: Server) = Watch.moved(context, server)

    fun leave() {
        if (session == null) return
        call?.hangUp()
        Library.quiet()
        ShareTargets.clear(context)
        carTrial(false)
        heard.forget()
        // A sign-in left half way is of the account that began it.
        linking.close()
        following?.cancel()
        Notices.forget(context)
        Alarms.forget(context)
        // Nothing of the server stays on the screens of the device.
        shelf.forget()
        backgroundFolder(context).deleteRecursively()
        forget { unsubscribe() }
        scope.launch { redraw(context) }
    }
}

/** Asked of the car app library through its provider, which the car keeps up to date. */
private fun onACar(context: Context): Boolean {
    val state =
        Uri
            .Builder()
            .scheme("content")
            .authority("androidx.car.app.connection")
            .build()
    return context.contentResolver.query(state, arrayOf(CarConnection.CAR_CONNECTION_STATE), null, null, null)?.use {
        it.moveToFirst() && it.getInt(0) == CarConnection.CONNECTION_TYPE_PROJECTION
    } == true
}
