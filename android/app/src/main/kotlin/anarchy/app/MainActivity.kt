package anarchy.app

import anarchy.app.notify.Alive
import anarchy.app.screens.Root
import android.content.Intent
import android.net.ConnectivityManager
import android.net.Network
import android.os.Bundle
import android.view.WindowManager
import androidx.activity.ComponentActivity
import androidx.activity.compose.setContent
import androidx.activity.enableEdgeToEdge
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.launch

/** Where a notice or a shortcut of the icon may lead, as the addresses of the web. */
private val PLACE = Regex("#/(nova|falar|pedidos|conversa/[A-Za-z0-9_-]{1,64})?")

const val EXTRA_PLACE = "place"

class MainActivity : ComponentActivity() {
    private var letGo: (() -> Unit)? = null
    private var secrets = false

    /** What a notice or a shortcut asked to see, until a screen takes it. */
    var asked by mutableStateOf<String?>(null)

    /** Whether the shortcut to talk was pressed and nothing listens yet. */
    var talking by mutableStateOf(false)

    /** What another app shared, until the person does something with it. */
    var shared by mutableStateOf<Shared?>(null)

    private val network =
        object : ConnectivityManager.NetworkCallback() {
            override fun onAvailable(network: Network) = graph.tell { retryNow() }
        }

    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        enableEdgeToEdge()
        if (savedInstanceState == null) take(intent)
        guard()
        setContent { Root(this) }
    }

    override fun onNewIntent(intent: Intent) {
        super.onNewIntent(intent)
        take(intent)
    }

    /** Any app can start this screen, so only a place of the app itself is followed. */
    private fun take(intent: Intent) {
        if (!intent.shares()) {
            asked = intent.getStringExtra(EXTRA_PLACE)?.takeIf(PLACE::matches)
        } else if (intent.flags and Intent.FLAG_ACTIVITY_LAUNCHED_FROM_HISTORY == 0) {
            // Read once: opening the app again from the list of recent ones brings the same intent.
            graph.scope.launch(Dispatchers.IO) { shared = readShared(intent) }
        }
    }

    override fun onStart() {
        super.onStart()
        letGo = graph.hold()
        graph.seen()
        // The system may have ended it, or the device started again.
        if (graph.choices.keepOpen && graph.session != null) Alive.start(this)
        getSystemService(ConnectivityManager::class.java).registerDefaultNetworkCallback(network)
    }

    override fun onStop() {
        super.onStop()
        graph.unseen()
        getSystemService(ConnectivityManager::class.java).unregisterNetworkCallback(network)
        letGo?.invoke()
    }

    fun secret(on: Boolean) {
        secrets = on
        guard()
    }

    /**
     * Screens with a secret on them, and every screen of an app that is locked, stay out of
     * screenshots and of the list of recent apps.
     */
    fun guard() {
        if (graph.guarded && (secrets || graph.choices.lock)) {
            window.addFlags(WindowManager.LayoutParams.FLAG_SECURE)
        } else {
            window.clearFlags(WindowManager.LayoutParams.FLAG_SECURE)
        }
    }
}
