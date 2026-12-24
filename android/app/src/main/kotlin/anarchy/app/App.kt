// The one thing that lives as long as the process: the server the app is in and what it knows of it.
package anarchy.app

import anarchy.app.car.CarCall
import anarchy.app.car.Library
import anarchy.app.car.Templates
import anarchy.app.notify.Notices
import anarchy.app.notify.noticeOf
import anarchy.app.voice.Player
import anarchy.app.widgets.Shelf
import anarchy.app.widgets.follow
import anarchy.app.widgets.redraw
import anarchy.shared.cache.Keeper
import anarchy.shared.cache.SqliteStore
import anarchy.shared.generated.Words
import anarchy.shared.link.Door
import anarchy.shared.link.LinkState
import anarchy.shared.link.Server
import anarchy.shared.look.wordsOf
import anarchy.shared.state.Session
import android.app.Application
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
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.Job
import kotlinx.coroutines.SupervisorJob
import kotlinx.coroutines.flow.first
import kotlinx.coroutines.launch
import java.time.ZoneId
import java.util.Locale

private const val GRACE_MS = 30_000L

/** The server lists this device by it (crates/server/src/access.rs). */
val DEVICE = "anarchy-android (Android ${Build.VERSION.RELEASE})"

class App : Application() {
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
}

val Context.graph: Graph get() = (applicationContext as App).graph

/** What the person chose on this device, apart from the entry. */
class Choices(
    context: Context,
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

    fun theme(value: String) {
        theme = value
        kept.edit { putString("theme", value) }
    }

    fun language(value: String) {
        language = value
        kept.edit { putString("language", value) }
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
) {
    val keeper = Keeper(context)
    private val store = SqliteStore(context)

    /** One thing at a time, away from the screen: the session asks for it. */
    val scope = CoroutineScope(SupervisorJob() + Dispatchers.Default.limitedParallelism(1))

    val choices = Choices(context)
    val shelf = Shelf(context)
    private var following: Job? = null

    /** What sounds, whichever screen asked for it. */
    val player = Player()

    var session by mutableStateOf<Session?>(null)
        private set

    private var holders = 0

    /** The one call of the car, while there is one: as the web keeps one in a tab. */
    @Volatile var carCall: CarCall? = null

    /** Whether a screen of the app is in front of the person. */
    @Volatile var visible = false
        private set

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
        keeper.server()?.let { session = open(it) }
    }

    fun language(): String = choices.language ?: Locale.getDefault().toLanguageTag()

    /** The language as the server takes it for the voice. */
    fun spoken(): String = if (language().startsWith("pt")) "pt" else "en"

    fun words(): Words = wordsOf(language())

    fun door(print: String? = null) = Door(DEVICE, print)

    private fun open(server: Server): Session {
        val made = Session(door(server.print), server, store, scope, ZoneId.systemDefault().id)
        made.onLook = { setting, value ->
            when (setting) {
                "theme" -> choices.theme(value)
                "language" -> choices.language(value)
            }
        }
        return made
    }

    fun carTrial(on: Boolean) {
        choices.carTrial(on)
        Templates.offer(context, on)
    }

    /** Does something with the session, in its own thread. */
    fun tell(action: suspend Session.() -> Unit) {
        val now = session ?: return
        scope.launch { now.action() }
    }

    /**
     * The link is open while somebody needs it: a screen that is seen, a notice being answered or
     * the connection the person asked to keep. What is given back lets go.
     */
    fun hold(): () -> Unit {
        scope.launch { if (holders++ == 0) session?.start() }
        var held = true
        return {
            scope.launch {
                if (held) {
                    held = false
                    if (--holders == 0) session?.stop()
                }
            }
        }
    }

    /** The widgets follow the session from the moment the app can be asked for this graph. */
    fun follow() {
        following?.cancel()
        following = session?.let { scope.follow(context, it) }
    }

    fun seen() {
        if (choices.lock && leftAt != 0L && SystemClock.elapsedRealtime() - leftAt >= grace) locked = true
        visible = true
        known = null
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
    fun unseen() {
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

    fun enter(server: Server) {
        val before = session
        keeper.keep(server)
        val made = open(server)
        session = made
        follow()
        scope.launch {
            before?.stop()
            if (holders > 0) made.start()
        }
    }

    fun leave() {
        val before = session ?: return
        carCall?.hangUp()
        Library.quiet()
        carTrial(false)
        session = null
        following?.cancel()
        keeper.forget()
        Notices.forget(context)
        // Nothing of the server stays on the screens of the device.
        shelf.forget()
        scope.launch {
            redraw(context)
            before.unsubscribe()
            before.stop()
            store.erase()
        }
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
