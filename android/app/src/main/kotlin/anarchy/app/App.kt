// The one thing that lives as long as the process: the server the app is in and what it knows of it.
package anarchy.app

import anarchy.app.notify.Notices
import anarchy.app.widgets.Shelf
import anarchy.app.widgets.follow
import anarchy.app.widgets.redraw
import anarchy.shared.cache.Keeper
import anarchy.shared.cache.SqliteStore
import anarchy.shared.generated.Words
import anarchy.shared.link.Door
import anarchy.shared.link.Server
import anarchy.shared.look.wordsOf
import anarchy.shared.state.Session
import android.app.Application
import android.content.Context
import android.content.res.Configuration
import android.os.Build
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import androidx.core.content.edit
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.Job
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
    val shelf = Shelf(context)
    private var following: Job? = null

    var session by mutableStateOf<Session?>(null)
        private set

    private var holders = 0

    /** Whether a screen of the app is in front of the person. */
    @Volatile var visible = false

    /** Off only while a test takes pictures of the screens. */
    var guarded = true

    init {
        keeper.server()?.let { session = open(it) }
    }

    fun language(): String = choices.language ?: Locale.getDefault().toLanguageTag()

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

    /** The widgets follow the session from the moment the app can be asked for this graph. */
    fun follow() {
        following?.cancel()
        following = session?.let { scope.follow(context, it) }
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
