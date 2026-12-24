package anarchy.app

import anarchy.app.notify.Alive
import anarchy.app.screens.Root
import android.content.Intent
import android.os.Bundle
import android.view.WindowManager
import androidx.activity.ComponentActivity
import androidx.activity.compose.setContent
import androidx.activity.enableEdgeToEdge
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue

/** Where a notice may lead: the first screen or a conversation, as the addresses of the web. */
private val PLACE = Regex("#/(conversa/[A-Za-z0-9_-]{1,64})?")

const val EXTRA_PLACE = "place"

class MainActivity : ComponentActivity() {
    private var letGo: (() -> Unit)? = null

    /** What a notice asked to see, until a screen takes it. */
    var asked by mutableStateOf<String?>(null)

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
        // "Open on the phone" of the watch comes as an address: anarchybot://open/conversa/…
        val place = intent.getStringExtra(EXTRA_PLACE) ?: intent.data?.let { "#${it.path}" }
        asked = place?.takeIf(PLACE::matches)
    }

    override fun onStart() {
        super.onStart()
        letGo = graph.seen()
        graph.visible = true
        // The system may have ended it, or the device started again.
        if (graph.choices.keepOpen && graph.session != null) Alive.start(this)
    }

    override fun onStop() {
        super.onStop()
        graph.visible = false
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
