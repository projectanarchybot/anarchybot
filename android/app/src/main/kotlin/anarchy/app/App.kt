// The one thing that lives as long as the process: the server the app is in and what it knows of it.
package anarchy.app

import anarchy.app.call.Ear
import anarchy.app.call.LiveCall
import anarchy.app.call.microphone
import anarchy.app.call.rings
import anarchy.app.car.Library
import anarchy.app.car.Templates
import anarchy.app.notify.Notices
import anarchy.shared.cache.Keeper
import anarchy.shared.cache.SqliteStore
import anarchy.shared.generated.Words
import anarchy.shared.link.Door
import anarchy.shared.link.Server
import anarchy.shared.look.wordsOf
import anarchy.shared.state.Session
import android.app.Application
import android.content.Context
import android.net.Uri
import android.os.Build
import androidx.car.app.connection.CarConnection
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import androidx.core.content.edit
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.SupervisorJob
import kotlinx.coroutines.launch
import java.time.ZoneId
import java.util.Locale

/** The server lists this device by it (crates/server/src/access.rs). */
val DEVICE = "anarchy-android (Android ${Build.VERSION.RELEASE})"

class App : Application() {
    lateinit var graph: Graph
        private set

    override fun onCreate() {
        super.onCreate()
        graph = Graph(this)
        Notices.channels(this, graph.words())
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

    /** Told when the theme or the language changes. */
    var onLook: () -> Unit = {}

    fun theme(value: String) {
        theme = value
        kept.edit { putString("theme", value) }
        onLook()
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

    fun notices(value: Boolean) {
        notices = value
        kept.edit { putBoolean("notices", value) }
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

    var session by mutableStateOf<Session?>(null)
        private set

    private var holders = 0

    /** The one call of this device, while there is one: as the web keeps one in a tab. */
    var call by mutableStateOf<LiveCall?>(null)

    /** Where the voice of the person comes from. A test speaks for itself. */
    var ears: () -> Ear = ::microphone

    /** The conversation whose call could not be made and why, until the person has seen it. */
    var callProblem by mutableStateOf<Pair<String, String>?>(null)

    /** Whether a screen of the app is in front of the person. */
    @Volatile var visible = false

    /** Whether the phone is showing on a car. A test says so for itself. */
    var driving: () -> Boolean = { onACar(context) }

    /** Off only while a test takes pictures of the screens. */
    var guarded = true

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
        rings(context, scope, made)
        choices.onLook = { scope.launch { made.device(choices.theme, spoken()) } }
        choices.onLook()
        return made
    }

    fun callFailed(conversationId: String) {
        callProblem = conversationId to words().call_failed
    }

    fun carTrial(on: Boolean) {
        choices.carTrial(on)
        Templates.offer(context, on)
    }

    /** Does something with the session, in its own thread. */
    fun tell(action: Session.() -> Unit) {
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

    fun enter(server: Server) {
        val before = session
        keeper.keep(server)
        val made = open(server)
        session = made
        scope.launch {
            before?.stop()
            if (holders > 0) made.start()
        }
    }

    fun leave() {
        val before = session ?: return
        call?.hangUp()
        Library.quiet()
        carTrial(false)
        session = null
        keeper.forget()
        Notices.forget(context)
        scope.launch {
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
