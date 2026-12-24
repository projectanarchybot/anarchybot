// What the car does with the app, done by a client of its own: a notice answered and marked as read
// as Android Auto does it, the audio browsed and played by a media controller, and a call. What only
// a car can tell (how it draws, its own voice and sound) is not tried here.
package anarchy.app

import anarchy.app.car.CarCall
import anarchy.app.car.Library
import anarchy.app.notify.AnswerReceiver
import anarchy.shared.contract.Command
import anarchy.shared.link.Server
import anarchy.testing.VOICE_ON
import anarchy.testing.tellServer
import anarchy.testing.until
import android.app.Instrumentation
import android.app.NotificationManager
import android.content.ComponentName
import android.content.Intent
import android.os.Bundle
import androidx.core.app.NotificationCompat
import androidx.core.app.RemoteInput
import androidx.media3.common.MediaItem
import androidx.media3.common.Player
import androidx.media3.session.MediaBrowser
import androidx.media3.session.SessionToken
import com.google.common.util.concurrent.ListenableFuture
import kotlinx.serialization.json.buildJsonObject
import kotlinx.serialization.json.put
import kotlinx.serialization.json.putJsonObject
import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import java.util.concurrent.TimeUnit

private const val WAIT_SECONDS = 20L
private const val KEPT = "Receita de pão"

/** Turns the voice of the server on and keeps one thing to read later: the app has no screen for either. */
private fun prepareSomethingToHear(server: Server) {
    val item =
        buildJsonObject {
            putJsonObject("item") {
                put("kind", "bookmark")
                put("title", KEPT)
            }
        }
    tellServer(server, VOICE_ON, Command("saveItem", item))
}

class FromTheCar(
    private val instrumentation: Instrumentation,
) {
    private val context = instrumentation.targetContext
    private val graph = context.graph
    private val notices = context.getSystemService(NotificationManager::class.java)
    private val words get() = graph.words()

    private fun notice(tag: String) = notices.activeNotifications.find { it.tag == tag }?.notification

    private fun action(
        tag: String,
        semantic: Int,
    ) = notice(tag)?.let { made -> NotificationCompat.getInvisibleActions(made).find { it.semanticAction == semantic } }

    private fun told(tag: String) =
        notice(tag)
            ?.let(NotificationCompat.MessagingStyle::extractMessagingStyleFromNotification)
            ?.messages
            .orEmpty()
            .map { it.text?.toString().orEmpty() }

    private fun lastSaid(tag: String) = told(tag).lastOrNull().orEmpty()

    /**
     * Told by itself: a notice that was answered keeps the end from before under what was said, and
     * another end may still come while the bot is at work.
     */
    private fun endTold(tag: String) =
        told(tag).singleOrNull() == words.botState["done"] &&
            graph.session
                ?.state
                ?.value
                ?.workspace
                ?.live
                .orEmpty()
                .none { it.conversationId == tag }

    /** The action as it was seen: the notice may be posted again between two looks. */
    private fun awaitAction(
        otherwise: String,
        tag: String,
        semantic: Int,
    ): NotificationCompat.Action {
        var seen: NotificationCompat.Action? = null
        until(otherwise) { action(tag, semantic).also { seen = it } != null }
        return requireNotNull(seen)
    }

    /** As the car does: what was said is written into the intent of the action of reply. */
    private fun answerByVoice(
        tag: String,
        said: String,
    ) {
        val reply = awaitAction("no notice to answer by voice", tag, NotificationCompat.Action.SEMANTIC_ACTION_REPLY)
        val filled = Intent()
        val results = Bundle().apply { putCharSequence(AnswerReceiver.SAID, said) }
        RemoteInput.addResultsToIntent(requireNotNull(reply.remoteInputs), filled, results)
        requireNotNull(reply.actionIntent).send(context, 0, filled)
    }

    private fun asked() =
        graph.session
            ?.state
            ?.value
            ?.workspace
            ?.requests
            .orEmpty()

    /** With the app out of sight and the link kept, so that the notices are the way. */
    fun answersNotices(talk: String) {
        // What was left from before would be answered in place of what comes.
        notices.cancelAll()
        graph.tell { send(talk, "use bash make") }
        until("the request did not say that it waits") { lastSaid(talk).contains(words.app_waitsOnPhone) }
        answerByVoice(talk, "talvez depois")
        until("doubt was not said back") { lastSaid(talk).contains(words.app_saidUnsure) }
        assertTrue("doubt answered a request", asked().isNotEmpty())
        answerByVoice(talk, "não")
        until("the no by voice did not answer") { asked().isEmpty() }
        // What was understood is said back, unless the end of the work has already taken its place.
        until("nothing said after the no") {
            lastSaid(talk).contains(words.app_saidRefused) || lastSaid(talk) == words.botState["done"]
        }

        notices.cancelAll()
        graph.tell { send(talk, "echo pronto de novo") }
        until("no notice of the answer") { endTold(talk) }
        answerByVoice(talk, "echo do carro")
        until("what was said by voice did not reach the bot") {
            graph.session
                ?.state
                ?.value
                ?.conversations
                ?.get(talk)
                ?.messages
                ?.any { it.agentId != null && it.text.startsWith("do carro") } == true
        }
        // The end of that answer is a notice of its own, which would come after the one read here.
        until("the end of what was asked by voice was not told") { endTold(talk) }

        awaitAction("no action to mark as read", talk, NotificationCompat.Action.SEMANTIC_ACTION_MARK_AS_READ)
        // An end of the same work may still be told after the notice was read: it is read as well.
        until("the notice read in the car stayed") {
            action(talk, NotificationCompat.Action.SEMANTIC_ACTION_MARK_AS_READ)?.actionIntent?.send()
            notice(talk) == null
        }
    }

    private fun <T> onMain(deed: () -> T): T {
        var made: Result<T>? = null
        instrumentation.runOnMainSync { made = runCatching(deed) }
        return requireNotNull(made).getOrThrow()
    }

    private fun <T> answered(asked: () -> ListenableFuture<T>): T = onMain(asked).get(WAIT_SECONDS, TimeUnit.SECONDS)

    private fun MediaBrowser.rows() = requireNotNull(answered { getChildren("root", 0, 20, null) }.value)

    private fun MediaBrowser.firstTitle() =
        rows()
            .first()
            .mediaMetadata.title
            ?.toString()

    fun playsWhatThereIsToHear() {
        val token = SessionToken(context, ComponentName(context, Library::class.java))
        val browser = answered { MediaBrowser.Builder(context, token).buildAsync() }
        try {
            assertEquals(words.app_voiceOff, browser.firstTitle())
            prepareSomethingToHear(requireNotNull(graph.session).server)
            until("what was kept is not listed") { browser.firstTitle() == words.app_heardLater }
            answered { browser.search("receita", null) }
            assertEquals(1, requireNotNull(answered { browser.getSearchResult("receita", 0, 20, null) }.value).size)
            val row = browser.rows().first()
            onMain {
                browser.setMediaItem(MediaItem.Builder().setMediaId(row.mediaId).build())
                browser.prepare()
                browser.play()
            }
            // Ready only when the server gave the sound to who proved to be the app.
            until("the audio did not play") {
                onMain {
                    assertEquals(null, browser.playerError)
                    browser.mediaItemCount == 1 &&
                        (browser.playbackState == Player.STATE_READY || browser.playbackState == Player.STATE_ENDED)
                }
            }
            assertEquals(KEPT, onMain { browser.mediaMetadata.title?.toString() })
        } finally {
            onMain { browser.release() }
        }
    }

    /** The call as the screen of the car starts it, with the voice already on. */
    fun calls(
        talk: String,
        name: String,
    ) {
        var failed = false
        assertTrue("the call did not start", CarCall.start(context, talk, name) { failed = true })
        until("no notice of the call") { notice("calls") != null }
        graph.call?.hangUp()
        until("the call did not end") { notice("calls") == null }
        assertTrue("the server did not take the call", !failed)
    }
}
