// The one screen of the system the watch app has: what it shows is up to the pages.
package anarchy.watch

import anarchy.shared.look.LocalWords
import anarchy.shared.state.TeamState
import anarchy.watch.record.Uploads
import anarchy.watch.screens.Root
import anarchy.watch.ui.AsDrawn
import android.content.Intent
import android.os.Bundle
import android.view.WindowManager
import androidx.activity.ComponentActivity
import androidx.activity.compose.setContent
import androidx.compose.runtime.CompositionLocalProvider

/** What a card of the face, a complication or a notice asked to see. */
const val EXTRA_PAGE = "page"
const val EXTRA_PLACE = "place"

private val PLACE = Regex("#/conversa/([A-Za-z0-9_-]{1,64})")

class MainActivity : ComponentActivity() {
    private var letGo: (() -> Unit)? = null

    val pages = Pages()

    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        addOnNewIntentListener(::take)
        if (savedInstanceState == null) take(intent)
        setContent {
            CompositionLocalProvider(LocalWords provides graph.words()) {
                AsDrawn { Root(this) }
            }
        }
    }

    /** Any app can start this screen, so only a page or a place of the app itself is followed. */
    private fun take(intent: Intent) {
        val asked =
            when (intent.getStringExtra(EXTRA_PAGE)) {
                "talk" -> Page.Talk(agentId = assistant(graph.session?.state?.value))
                "today" -> Page.Today
                "home" -> Page.Home
                // The mark of what is being heard leads back to it.
                "heard" -> graph.live?.let { Page.Call(it.conversationId) } ?: Page.Record
                else -> null
            }
        val place =
            intent.getStringExtra(EXTRA_PLACE)?.let { PLACE.matchEntire(it) }?.let { Page.Answer(it.groupValues[1], finished = true) }
        (place ?: asked)?.let(pages::go)
    }

    override fun onStart() {
        super.onStart()
        graph.visible = true
        // What was recorded without a network goes as soon as there is one.
        letGo = graph.seen { Uploads.send(graph) }
        graph.tell { graph.day.ask(this) }
        Uploads.send(graph)
    }

    override fun onStop() {
        super.onStop()
        graph.visible = false
        graph.tell { watching(null) }
        letGo?.invoke()
    }

    /** While something is heard or spoken live, the screen does not go dark. */
    fun awake(on: Boolean) {
        if (on) {
            window.addFlags(WindowManager.LayoutParams.FLAG_KEEP_SCREEN_ON)
        } else {
            window.clearFlags(WindowManager.LayoutParams.FLAG_KEEP_SCREEN_ON)
        }
    }
}

/** The main bot of the person, the first they made. */
fun assistant(state: TeamState?): String? = state?.assistantId ?: state?.bots?.firstOrNull()?.id
