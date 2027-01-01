package anarchy.app

import anarchy.app.notify.Alive
import anarchy.app.notify.Working
import anarchy.app.screens.Root
import anarchy.app.widgets.redraw
import android.content.Intent
import android.os.Build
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

/**
 * Where a notice, a widget or a shortcut of the icon may lead: a screen, a conversation, its call or
 * one to begin with a bot, as the addresses of the web.
 */
private val PLACE =
    Regex(
        "#/(novo-bot|falar|pedidos|rotinas|quadro|uso|prontos|configuracoes(/[A-Za-z]{1,20})?" +
            "|(conversa|ligacao|navegador)/[A-Za-z0-9_-]{1,64}" +
            "|nova(/[A-Za-z0-9_-]{1,64}(/(foto|gasto|tarefa|lista|falar|semana))?)?)?",
    )

const val EXTRA_PLACE = "place"
private const val KEPT_SHARED = "shared"

open class MainActivity : ComponentActivity() {
    private var letGo: (() -> Unit)? = null
    private var secrets = false

    /** What a notice or a shortcut asked to see, until a screen takes it. */
    var asked by mutableStateOf<String?>(null)

    /** Whether the shortcut to talk was pressed and nothing listens yet. */
    var talking by mutableStateOf(false)

    /** What the page of the server handed back at the end of a sign-in, until it is finished. Never logged. */
    var signedIn by mutableStateOf<String?>(null)

    /** What another app shared, until the person does something with it. */
    var shared by mutableStateOf<Shared?>(null)

    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        enableEdgeToEdge()
        // What the system shows first is what the app draws first: it goes at once, or the logo would leave twice.
        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.S) splashScreen.setOnExitAnimationListener { it.remove() }
        // What a notice asked for and was not reached yet, as while the person signs in, is not lost
        // with the screen.
        if (savedInstanceState == null) take(intent) else restore(savedInstanceState)
        guard()
        // Only out of nothing: not coming back, nor when this screen is made again. A lock covers it all.
        val opening = graph.cold && savedInstanceState == null && !graph.locked
        graph.cold = false
        setContent { Root(this, opening) }
    }

    override fun onSaveInstanceState(outState: Bundle) {
        super.onSaveInstanceState(outState)
        outState.putString(EXTRA_PLACE, asked)
        shared?.let { outState.putBundle(KEPT_SHARED, it.written()) }
    }

    private fun restore(saved: Bundle) {
        asked = saved.getString(EXTRA_PLACE)?.takeIf(PLACE::matches)
        shared = saved.getBundle(KEPT_SHARED)?.let(::sharedOf)
    }

    override fun onNewIntent(intent: Intent) {
        super.onNewIntent(intent)
        take(intent)
    }

    /** Any app can start this screen, so only a place of the app itself is followed. */
    private fun take(intent: Intent) {
        if (intent.data?.host == "signin") {
            if (intent.flags and Intent.FLAG_ACTIVITY_LAUNCHED_FROM_HISTORY == 0) signedIn = intent.dataString
        } else if (!intent.shares()) {
            // "Open on the phone" of the watch comes as an address: anarchybot://open/conversa/…
            val place = intent.getStringExtra(EXTRA_PLACE) ?: intent.data?.let { "#${it.path}" }
            asked = place?.takeIf(PLACE::matches)
        } else if (intent.flags and Intent.FLAG_ACTIVITY_LAUNCHED_FROM_HISTORY == 0) {
            // Read once: opening the app again from the list of recent ones brings the same intent.
            graph.scope.launch(Dispatchers.IO) { shared = readShared(intent) }
        }
    }

    override fun onStart() {
        super.onStart()
        letGo = graph.seen()
        graph.onScreen()
        graph.updating.resumed(this)
        // The system may have ended it, or the device started again.
        if (graph.choices.keepOpen && graph.session != null) Alive.start(this)
    }

    override fun onResume() {
        super.onResume()
        // Back from the browser with nothing: it was closed before the sign-in ended.
        if (signedIn == null) graph.linking.back()
    }

    override fun onStop() {
        super.onStop()
        graph.offScreen()
        // What was chosen here, and the work going on, show outside from now on.
        graph.tell {
            Working.follow(applicationContext, server.key, state.value)
            graph.scope.launch { redraw(applicationContext) }
        }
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
