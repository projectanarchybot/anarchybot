// The one thing that lives as long as the process: the server the app is in and what it knows of it.
package anarchy.app

import anarchy.app.car.CarCall
import anarchy.app.car.Library
import anarchy.app.car.Templates
import anarchy.app.notify.Notices
import anarchy.app.wear.Watch
import anarchy.shared.link.Hears
import anarchy.shared.link.Server
import anarchy.shared.state.Joined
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
import java.util.Locale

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
        Notices.channels(this, graph.words())
    }

    override fun heard(
        path: String,
        data: ByteArray,
    ) = Watch.heard(this, path, data)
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

    fun notices(value: Boolean) {
        notices = value
        kept.edit { putBoolean("notices", value) }
    }
}

class Graph(
    private val context: Context,
) : Joined(context, DEVICE) {
    val choices = Choices(context)

    /** The one call of the car, while there is one: as the web keeps one in a tab. */
    @Volatile var carCall: CarCall? = null

    /** Whether a screen of the app is in front of the person. */
    @Volatile var visible = false

    /** Whether the phone is showing on a car. A test says so for itself. */
    var driving: () -> Boolean = { onACar(context) }

    /** Off only while a test takes pictures of the screens. */
    var guarded = true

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
        return made
    }

    fun carTrial(on: Boolean) {
        choices.carTrial(on)
        Templates.offer(context, on)
    }

    fun leave() {
        if (session == null) return
        carCall?.hangUp()
        Library.quiet()
        carTrial(false)
        Notices.forget(context)
        forget { unsubscribe() }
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
