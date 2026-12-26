// The one thing that lives as long as the process of the watch: the server it is in and what it knows of it.
package anarchy.watch

import anarchy.shared.link.Hears
import anarchy.shared.link.Server
import anarchy.shared.state.Joined
import anarchy.shared.state.Session
import anarchy.shared.voice.Player
import anarchy.watch.data.Day
import anarchy.watch.glance.Glances
import anarchy.watch.live.LiveCall
import anarchy.watch.notify.FromPhone
import anarchy.watch.notify.Notices
import anarchy.watch.record.Recorder
import android.app.Application
import android.content.Context
import android.os.Build
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import androidx.wear.phone.interactions.notifications.BridgingConfig
import androidx.wear.phone.interactions.notifications.BridgingManager
import kotlinx.coroutines.launch
import java.util.Locale

/** The server lists this device by it (crates/server/src/access.rs). */
val DEVICE = "anarchy-android (Wear OS ${Build.VERSION.RELEASE})"

class WatchApp :
    Application(),
    Hears {
    val graph by lazy { Graph(this) }

    override fun onCreate() {
        super.onCreate()
        Notices.channels(this, graph.words())
    }

    override fun heard(
        path: String,
        data: ByteArray,
    ) = FromPhone.heard(this, path, data)
}

val Context.graph: Graph get() = (applicationContext as WatchApp).graph

class Graph(
    val context: Context,
) : Joined(context, DEVICE, "Android watch") {
    val day = Day(context)

    /** Plays what the server speaks, one thing at a time. */
    val player = Player()

    /** The call, or the recording of a meeting, while there is one. */
    var live by mutableStateOf<LiveCall?>(null)
    var recorder by mutableStateOf<Recorder?>(null)

    /** The ring the person said to take from its notice, until its screen takes it. */
    var answering by mutableStateOf<String?>(null)

    /** The ring already taken or left here, which may be told a while longer. */
    var dismissed by mutableStateOf<String?>(null)

    /** The conversation whose call the server refused, until it is said. */
    var refused by mutableStateOf<String?>(null)

    init {
        restore()
        ownNotices()
    }

    override fun language(): String = Locale.getDefault().toLanguageTag()

    /** The watch is one more screen of the person: unsaid, no bot rings for who has only it open. */
    override fun open(server: Server): Session = super.open(server).also { made -> scope.launch { made.device("dark", spoken()) } }

    override fun enter(server: Server) {
        super.enter(server)
        ownNotices()
    }

    fun leave() {
        if (session == null) return
        live?.hangUp()
        player.stop()
        day.forget()
        Notices.forget(context)
        forget()
        ownNotices()
        Glances.update(context)
    }

    /** While signed in, the watch shows its own notices, and those of the phone are not copied to it. */
    private fun ownNotices() {
        BridgingManager.fromContext(context).setConfig(BridgingConfig.Builder(context, session == null).build())
    }
}
