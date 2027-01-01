// Linking a service, from the touch on the button to the person coming back from the browser, as
// web/src/shop/linking.svelte.ts. The sign-in belongs to the server: nothing of it stays on the phone.
package anarchy.app.screens

import anarchy.app.Choices
import anarchy.app.MainActivity
import anarchy.app.graph
import anarchy.shared.contract.LinkedNext
import anarchy.shared.contract.StoreCommands
import anarchy.shared.contract.Wire
import anarchy.shared.state.PageQuestions
import anarchy.shared.things.signInAddress
import android.content.ActivityNotFoundException
import android.content.Intent
import android.os.Bundle
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import androidx.core.net.toUri

/** Past this, nobody is coming back from the page they were sent to. */
const val SIGN_IN_MS = 10 * 60 * 1000L

/** A service whose page is open, and the conversation it was offered in, if in one. */
data class Opened(
    val key: String,
    val conversation: String = "",
)

enum class LinkStep { Idle, Busy, Waiting, Closed, Slow, Unwelcome, AtTheComputer }

class Linking(
    private val choices: Choices,
) {
    var opened by mutableStateOf(choices.signing())
        private set

    /** Restored after the system closed the app, the person is back with nothing from the browser yet. */
    var step by mutableStateOf(if (opened == null) LinkStep.Idle else LinkStep.Closed)
        private set
    var failure by mutableStateOf("")
        private set

    fun open(opened: Opened) {
        if (this.opened != opened) reset()
        this.opened = opened
    }

    fun close() {
        reset()
        opened = null
    }

    fun reset() {
        step = LinkStep.Idle
        failure = ""
        choices.signing(null)
    }

    fun slow() {
        if (step == LinkStep.Waiting || step == LinkStep.Closed) step = LinkStep.Slow
    }

    /** The person is back and the browser brought nothing: it was closed before finishing. */
    fun back() {
        if (step == LinkStep.Waiting) step = LinkStep.Closed
    }

    /** A second touch while the first is being answered does nothing. */
    fun start(
        activity: MainActivity,
        key: String,
        house: Boolean,
    ) {
        if (step == LinkStep.Busy) return
        step = LinkStep.Busy
        failure = ""
        val words = activity.graph.words()
        activity.graph.tell {
            askOnce(StoreCommands.linkService(key, house)) { reply ->
                val next = reply.body["linked"]?.let { Wire.decodeFromJsonElement(LinkedNext.serializer(), it) }
                when {
                    next == null -> {
                        step = LinkStep.Idle
                        failure = words.refusal[reply.reason] ?: reply.error.orEmpty()
                    }
                    next.state == "visit" -> visit(activity, next.path)
                    next.state == "unwelcome" -> step = LinkStep.Unwelcome
                    next.state == "atTheComputer" -> step = LinkStep.AtTheComputer
                    else -> step = LinkStep.Idle
                }
                read(PageQuestions.settings)
            }
        }
    }

    private fun visit(
        activity: MainActivity,
        path: String,
    ) = activity.graph.tell {
        // Only the way of the server into a sign-in, and only a page of the web out of it.
        val page = path.takeIf { it.startsWith("/oauth/go?") }?.let { signInPage(it) }
        val address = page?.toUri()?.takeIf { it.scheme == "https" || it.scheme == "http" }
        if (address == null) {
            step = LinkStep.Idle
            failure = activity.graph.words().unreachable
            return@tell
        }
        // A tab of the browser over the app, where there is one that does it.
        val tab = Intent(Intent.ACTION_VIEW, address)
        tab.putExtras(Bundle().apply { putBinder("android.support.customtabs.extra.SESSION", null) })
        try {
            activity.startActivity(tab)
            choices.signing(opened)
            step = LinkStep.Waiting
        } catch (_: ActivityNotFoundException) {
            step = LinkStep.Idle
            failure = activity.graph.words().unreachable
        }
    }

    /** `link` is what the page of the server handed to the app on the way back. */
    fun finish(
        activity: MainActivity,
        link: String,
    ) {
        val words = activity.graph.words()
        step = LinkStep.Busy
        activity.graph.tell {
            val address = signInAddress(server.origin, link)
            if (address == null) {
                step = LinkStep.Idle
                return@tell
            }
            ask(StoreCommands.finishSignIn(address)) { reply ->
                step = LinkStep.Idle
                choices.signing(null)
                failure = if (reply.error == null) "" else words.refusal[reply.reason] ?: reply.error.orEmpty()
                read(PageQuestions.settings)
            }
        }
    }
}
