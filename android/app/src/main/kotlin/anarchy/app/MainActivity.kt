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

/** Where a notice may lead: the first screen, a conversation or its call, as the addresses of the web. */
private val PLACE = Regex("#/((conversa|ligacao)/[A-Za-z0-9_-]{1,64})?")

const val EXTRA_PLACE = "place"

class MainActivity : ComponentActivity() {
    private var letGo: (() -> Unit)? = null

    /** What a notice asked to see, until a screen takes it. */
    var asked by mutableStateOf<String?>(null)

    private val network =
        object : ConnectivityManager.NetworkCallback() {
            override fun onAvailable(network: Network) = graph.tell { retryNow() }
        }

    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        enableEdgeToEdge()
        if (savedInstanceState == null) take(intent)
        setContent { Root(this) }
    }

    override fun onNewIntent(intent: Intent) {
        super.onNewIntent(intent)
        take(intent)
    }

    /** Any app can start this screen, so only a place of the app itself is followed. */
    private fun take(intent: Intent) {
        asked = intent.getStringExtra(EXTRA_PLACE)?.takeIf(PLACE::matches)
    }

    override fun onStart() {
        super.onStart()
        letGo = graph.hold()
        graph.visible = true
        // The system may have ended it, or the device started again.
        if (graph.choices.keepOpen && graph.session != null) Alive.start(this)
        getSystemService(ConnectivityManager::class.java).registerDefaultNetworkCallback(network)
    }

    override fun onStop() {
        super.onStop()
        graph.visible = false
        getSystemService(ConnectivityManager::class.java).unregisterNetworkCallback(network)
        letGo?.invoke()
    }

    /** Screens with a secret on them stay out of screenshots and of the list of recent apps. */
    fun secret(on: Boolean) {
        if (on && graph.guarded) {
            window.addFlags(WindowManager.LayoutParams.FLAG_SECURE)
        } else {
            window.clearFlags(WindowManager.LayoutParams.FLAG_SECURE)
        }
    }
}
