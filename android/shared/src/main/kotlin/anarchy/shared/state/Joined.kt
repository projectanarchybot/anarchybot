// What the app of the phone and that of the watch both hold while their process lives: the server
// they are in and the link to it.
package anarchy.shared.state

import anarchy.shared.cache.Keeper
import anarchy.shared.cache.SqliteStore
import anarchy.shared.generated.Service
import anarchy.shared.generated.Words
import anarchy.shared.link.Account
import anarchy.shared.link.Door
import anarchy.shared.link.LinkState
import anarchy.shared.link.Near
import anarchy.shared.link.Said
import anarchy.shared.link.Server
import anarchy.shared.link.Why
import anarchy.shared.link.askedOf
import anarchy.shared.look.wordsOf
import android.content.Context
import android.net.ConnectivityManager
import android.net.Network
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.Job
import kotlinx.coroutines.SupervisorJob
import kotlinx.coroutines.flow.distinctUntilChanged
import kotlinx.coroutines.flow.filter
import kotlinx.coroutines.flow.map
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext
import java.net.URI
import java.time.ZoneId
import javax.net.ssl.SSLSocketFactory

/** Between two askings of where a computer of the account is, while it is not reached. */
private const val SOUGHT_MS = 30_000L

/**
 * `device` is the name the server lists it by, and `kind` how the account lists it. What extends this calls [restore]
 * once it is built.
 */
abstract class Joined(
    context: Context,
    private val device: String,
    private val kind: String,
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

    /** A door to this server, with the way to it at home when it came through the account. */
    fun door(server: Server) =
        Door(
            device,
            server.print,
            server.computer?.let { Near(URI(server.origin).host, server.house, { SSLSocketFactory.getDefault() as SSLSocketFactory }) },
        )

    /** Where the accounts are, from the domain of the service. The walks of the tests put their own, or none. */
    var site: String? = "https://${Service.DOMAIN}"
        set(value) {
            field = value
            made = null
        }

    private var made: Pair<Account, SigningIn>? = null

    private fun accounts(): Pair<Account, SigningIn>? {
        val where = site ?: return null
        made?.let { return it }
        val account = Account(where, keeper.site, kind, { keeper.site = it })
        return (account to SigningIn(account, keeper, { door(it) }, scope, ::enter)).also { made = it }
    }

    val account: Account? get() = accounts()?.first

    /** Coming in through the account, while there is one. */
    val signingIn: SigningIn? get() = accounts()?.second

    /** Whether the person can say again by the account that it is them: the app came to this server by it. */
    val byAccount: Boolean get() = session?.server?.computer != null && keeper.signed() != null

    /** The confirmation of the site for what the server sent to `page`, by the password. Blocks. */
    fun confirm(
        page: String,
        password: String,
    ): Said<String> {
        val token = keeper.signed()?.token ?: return Said.Failed(Why.SignedOut)
        val computer = session?.server?.computer ?: return Said.Failed(Why.SignedOut)
        val asked = askedOf(page)
        val of = account
        if (asked == null || of == null) return Said.Failed(Why.Offline)
        return of.confirm(token, computer, password, asked)
    }

    private var watched: Job? = null
    private var soughtAt = 0L

    /** A computer of the account that is not reached may answer elsewhere now, at another port or at home. */
    private fun watch(made: Session) {
        watched?.cancel()
        if (made.server.computer == null) return
        watched =
            scope.launch {
                made.state
                    .map { it.link is LinkState.Offline }
                    .distinctUntilChanged()
                    .filter { it }
                    .collect { seek(made) }
            }
    }

    private suspend fun seek(made: Session) {
        val now = System.currentTimeMillis()
        if (now - soughtAt < SOUGHT_MS) return
        soughtAt = now
        made.near?.forget()
        val token = keeper.signed()?.token ?: return
        val asked = account ?: return
        val said = withContext(Dispatchers.IO) { asked.computers(token) }
        val found = (said as? Said.Got)?.value?.firstOrNull { it.id == made.server.computer } ?: return
        if (session !== made) return
        val server = made.server.copy(origin = found.address, label = found.label, house = found.house)
        if (server.origin == made.server.origin && server.house == made.server.house) return
        movedTo(server)
    }

    /** The same server at another place: nothing of it is asked for again. */
    fun movedTo(server: Server) {
        val now = session ?: return
        if (server.origin == now.server.origin) {
            now.near?.house = server.house
            keeper.keep(server)
        } else {
            enter(server)
        }
        moved(server)
    }

    /** What else learns where the server is now. */
    protected open fun moved(server: Server) = Unit

    protected open fun open(server: Server): Session =
        Session(door(server), server, store, scope, ZoneId.systemDefault().id, resting = { holds.resting })

    /** Goes back to the server the app was in. */
    protected fun restore() {
        keeper.server()?.let {
            val made = open(it)
            session = made
            watch(made)
        }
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
    fun hold(idle: Boolean = false): () -> Unit = holds.hold(idle)

    /** Holds the link for a screen that is seen, and tries again as soon as a network shows up. */
    fun seen(
        idle: Boolean = false,
        back: () -> Unit = {},
    ): () -> Unit {
        val network =
            object : ConnectivityManager.NetworkCallback() {
                override fun onAvailable(network: Network) {
                    tell {
                        near?.forget()
                        retryNow()
                    }
                    back()
                }
            }
        val networks = app.getSystemService(ConnectivityManager::class.java)
        networks.registerDefaultNetworkCallback(network)
        val letGo = hold(idle)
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
        watch(made)
        scope.launch {
            before?.stop()
            if (holds.any) made.start()
        }
    }

    /** Forgets the server and erases what was kept of it; `last` is what is still to be told to it. */
    protected fun forget(last: Session.() -> Unit = {}) {
        val before = session ?: return
        session = null
        watched?.cancel()
        // The device leaves the account too: it is one of those the person sees there.
        val token = keeper.signed()?.token
        val asked = account
        signingIn?.forget()
        keeper.forget()
        scope.launch {
            before.last()
            before.stop()
            store.erase()
            withContext(Dispatchers.IO) { token?.let { asked?.signOut(it) } }
        }
    }
}
