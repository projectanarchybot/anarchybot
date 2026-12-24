// What the app of the phone and that of the watch both hold while their process lives: the server
// they are in and the link to it.
package anarchy.shared.state

import anarchy.shared.cache.Keeper
import anarchy.shared.cache.SqliteStore
import anarchy.shared.generated.Words
import anarchy.shared.link.Door
import anarchy.shared.link.Server
import anarchy.shared.look.wordsOf
import android.content.Context
import android.net.ConnectivityManager
import android.net.Network
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.SupervisorJob
import kotlinx.coroutines.launch
import java.time.ZoneId

/** `device` is the name the server lists it by. What extends this calls [restore] once it is built. */
abstract class Joined(
    context: Context,
    private val device: String,
) {
    private val app = context.applicationContext
    val keeper = Keeper(app)
    private val store = SqliteStore(app)

    /** One thing at a time, away from the screen: the session asks for it. */
    val scope = CoroutineScope(SupervisorJob() + Dispatchers.Default.limitedParallelism(1))

    var session by mutableStateOf<Session?>(null)
        private set

    private val holds = Holds(scope, { session?.start() }, { session?.stop() })

    /** Whether a screen of the app is in front of the person. */
    @Volatile var visible = false

    abstract fun language(): String

    /** The language as the server takes it for the voice. */
    fun spoken(): String = if (language().startsWith("pt")) "pt" else "en"

    fun words(): Words = wordsOf(language())

    fun door(print: String? = null) = Door(device, print)

    protected open fun open(server: Server): Session = Session(door(server.print), server, store, scope, ZoneId.systemDefault().id)

    /** Goes back to the server the app was in. */
    protected fun restore() {
        keeper.server()?.let { session = open(it) }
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
    fun hold(): () -> Unit = holds.hold()

    /** Holds the link for a screen that is seen, and tries again as soon as a network shows up. */
    fun seen(back: () -> Unit = {}): () -> Unit {
        val network =
            object : ConnectivityManager.NetworkCallback() {
                override fun onAvailable(network: Network) {
                    tell { retryNow() }
                    back()
                }
            }
        val networks = app.getSystemService(ConnectivityManager::class.java)
        networks.registerDefaultNetworkCallback(network)
        val letGo = hold()
        return {
            networks.unregisterNetworkCallback(network)
            letGo()
        }
    }

    open fun enter(server: Server) {
        val before = session
        keeper.keep(server)
        val made = open(server)
        session = made
        scope.launch {
            before?.stop()
            if (holds.any) made.start()
        }
    }

    /** Forgets the server and erases what was kept of it; `last` is what is still to be told to it. */
    protected fun forget(last: Session.() -> Unit = {}) {
        val before = session ?: return
        session = null
        keeper.forget()
        scope.launch {
            before.last()
            before.stop()
            store.erase()
        }
    }
}
