// The notices of the system: what each says and what can be answered from it. Where the words of
// a request may be read with the device locked is the choice the person made in the system. One
// about a conversation is a message of its bot, which is what the car reads and answers by voice.
package anarchy.app.notify

import anarchy.app.EXTRA_PLACE
import anarchy.app.MainActivity
import anarchy.app.alarms.Ringing
import anarchy.app.call.RingActivity
import anarchy.app.graph
import anarchy.app.wear.Watch
import anarchy.shared.contract.Agent
import anarchy.shared.contract.Request
import anarchy.shared.generated.DarkPalette
import anarchy.shared.generated.Words
import anarchy.shared.glance.ANSWERED_FROM_OUTSIDE
import anarchy.shared.look.facePicture
import anarchy.shared.look.named
import anarchy.shared.look.pageWordsOf
import android.Manifest
import android.app.Notification
import android.app.NotificationChannel
import android.app.NotificationManager
import android.app.PendingIntent
import android.content.Context
import android.content.Intent
import android.content.pm.PackageManager
import android.media.AudioAttributes
import android.media.RingtoneManager
import android.os.Build
import android.os.Bundle
import androidx.compose.ui.graphics.asAndroidBitmap
import androidx.core.app.NotificationCompat
import androidx.core.app.Person
import androidx.core.app.RemoteInput
import androidx.core.graphics.drawable.IconCompat
import anarchy.shared.R as Shared

private const val REQUESTS = "requests"
private const val ANSWERS = "answers"
const val OPEN_CHANNEL = "open"
private const val CALLS = "calls"
private const val RINGING = "ringing"
private const val SAID_BACK = "saidBack"
private const val VERSIONS = "versions"

/** Those a voice may allow, as far as the app can tell: the server has the last word. */
private val BY_VOICE = setOf("read", "search", "web", "ask")

private const val FACE_PX = 128
private const val CONVERSATION = "#/conversa/"

/** The browser of a conversation. */
const val BROWSER_PLACE = "#/navegador/"

class Notice(
    /** Two notices with the same tag take each other's place. */
    val tag: String,
    val title: String,
    val body: String,
    val place: String = "#/",
    /** The request its buttons answer. */
    val approvalId: String? = null,
    /** Whether a yes said aloud may answer it. */
    val spoken: Boolean = false,
    /** What the person said back, when they did. */
    val replied: String? = null,
    /** Only shows what was sent: there is nothing new to announce. */
    val quiet: Boolean = false,
    /** What a locked device that hides the words says in their place. */
    val locked: String? = null,
) {
    val conversationId: String?
        get() = listOf(CONVERSATION, BROWSER_PLACE).firstOrNull(place::startsWith)?.let(place::removePrefix)

    fun with(
        body: String = this.body,
        approvalId: String? = this.approvalId,
        replied: String? = this.replied,
        quiet: Boolean = this.quiet,
    ) = Notice(tag, title, body, place, approvalId, spoken, replied, quiet, locked)
}

fun noticeOf(
    request: Request,
    name: String,
    words: Words,
) = Notice(
    tag = request.conversationId,
    title = words.wants(name, words.requestNames[request.approval.kind] ?: request.approval.kind),
    body =
        if (request.approval.proof) {
            pageWordsOf(words.language).browser_proof
        } else {
            request.approval.command ?: request.approval.target
        },
    place = "${if (request.approval.proof) BROWSER_PLACE else CONVERSATION}${request.conversationId}",
    approvalId = request.approval.id.takeIf { request.approval.kind in ANSWERED_FROM_OUTSIDE },
    spoken = request.approval.kind in BY_VOICE,
    locked = words.app_waitsForYou(name),
)

/** What a yes or a no said came to, to be said back. */
fun saidOutcome(
    words: Words,
    said: String?,
) = when (said) {
    "allowed" -> words.app_saidAllowed
    "refused" -> words.app_saidRefused
    "needsTouch" -> words.app_saidNeedsTouch
    "unsure" -> words.app_saidUnsure
    else -> words.unreachable
}

/** The bot as the system and the car show who wrote: its face and its name. */
fun botPerson(
    bot: Agent,
    name: String = bot.name,
): Person =
    Person
        .Builder()
        .setName(name)
        .setKey(bot.id)
        .setIcon(IconCompat.createWithBitmap(facePicture(bot.shape, DarkPalette.named(bot.color), FACE_PX).asAndroidBitmap()))
        .setBot(true)
        .build()

/** Who reads them. */
fun me(words: Words): Person =
    Person
        .Builder()
        .setName(words.you)
        .setKey("me")
        .build()

object Notices {
    fun channels(
        context: Context,
        words: Words,
    ) {
        val manager = context.getSystemService(NotificationManager::class.java)
        manager.createNotificationChannels(
            listOf(
                NotificationChannel(REQUESTS, words.app_channelRequests, NotificationManager.IMPORTANCE_HIGH),
                NotificationChannel(ANSWERS, words.app_channelAnswers, NotificationManager.IMPORTANCE_DEFAULT),
                NotificationChannel(OPEN_CHANNEL, words.app_channelOpen, NotificationManager.IMPORTANCE_MIN),
                NotificationChannel(CALLS, words.app_channelCall, NotificationManager.IMPORTANCE_DEFAULT),
                ringingChannel(words),
                Ringing.channel(words),
                NotificationChannel(WORKING_CHANNEL, words.app_channelWorking, NotificationManager.IMPORTANCE_LOW),
                NotificationChannel(VERSIONS, words.app_version_channel, NotificationManager.IMPORTANCE_LOW),
            ),
        )
    }

    /** A call that comes in sounds as the phone does. */
    private fun ringingChannel(words: Words) =
        NotificationChannel(RINGING, words.app_channelRinging, NotificationManager.IMPORTANCE_HIGH).apply {
            val usage = AudioAttributes.Builder().setUsage(AudioAttributes.USAGE_NOTIFICATION_RINGTONE).build()
            setSound(RingtoneManager.getDefaultUri(RingtoneManager.TYPE_RINGTONE), usage)
            enableVibration(true)
        }

    fun allowed(context: Context) =
        Build.VERSION.SDK_INT < Build.VERSION_CODES.TIRAMISU ||
            context.checkSelfPermission(Manifest.permission.POST_NOTIFICATIONS) == PackageManager.PERMISSION_GRANTED

    fun show(
        context: Context,
        words: Words,
        notice: Notice,
    ) {
        if (!allowed(context)) return
        val builder =
            NotificationCompat
                .Builder(context, if (notice.approvalId == null) ANSWERS else REQUESTS)
                .setSmallIcon(Shared.drawable.notice_mark)
                .setContentTitle(notice.title)
                .setContentText(notice.body)
                .setContentIntent(open(context, notice.place))
                .setAutoCancel(true)
                .setOnlyAlertOnce(notice.quiet)
                .setVisibility(NotificationCompat.VISIBILITY_PRIVATE)
                .addExtras(Bundle().apply { putBoolean(SAID_BACK, notice.replied != null) })
        // Out of the bundle the system folds an app's notices into: a touch on a line of one opens the
        // app where it was, and the proof is one touch away.
        if (notice.place.startsWith(BROWSER_PLACE)) builder.setGroup(notice.tag)
        val bot = botOf(context, notice)
        if (bot == null) {
            builder.setStyle(NotificationCompat.BigTextStyle().bigText(notice.body))
        } else {
            builder.setStyle(said(context, words, notice, bot))
            builder.setCategory(NotificationCompat.CATEGORY_MESSAGE)
            builder.addInvisibleAction(reply(context, words, notice))
            builder.addInvisibleAction(read(context, words, notice))
        }
        notice.locked?.let {
            val hidden =
                NotificationCompat
                    .Builder(context, REQUESTS)
                    .setSmallIcon(Shared.drawable.notice_mark)
                    .setContentTitle(it)
                    .setContentText(words.app_unlockToRead)
            builder.setPublicVersion(hidden.build())
        }
        notice.approvalId?.let {
            builder.addAction(answer(context, notice, it, "refuse", words.refuse))
            builder.addAction(answer(context, notice, it, "once", words.authorize))
        }
        context.getSystemService(NotificationManager::class.java).notify(notice.tag, 0, builder.build())
        // The watch shows its own, so that it can answer it; what only repeats is not sent again.
        if (!notice.quiet) Watch.told(context, notice)
    }

    /** Whose message it is: the bot of the conversation, or else the person's own, who takes an answer to what has none. */
    private fun botOf(
        context: Context,
        notice: Notice,
    ): Agent? {
        val state =
            context.graph.session
                ?.state
                ?.value ?: return null
        val conversationId = notice.conversationId ?: return state.assistantId?.let(state::agent)
        val agentId =
            state.workspace
                ?.conversations
                ?.find { it.id == conversationId }
                ?.agentIds
                ?.firstOrNull() ?: return null
        return state.agent(agentId)
    }

    private fun said(
        context: Context,
        words: Words,
        notice: Notice,
        bot: Agent,
    ): NotificationCompat.MessagingStyle {
        val sender = botPerson(bot, bot.name.ifEmpty { notice.title })
        val me = me(words)
        var text = if (notice.title == sender.name) notice.body else "${notice.title}: ${notice.body}"
        // Only the car needs to be told how it is answered: the phone shows the buttons.
        if (notice.approvalId != null && notice.replied == null && context.graph.driving()) {
            text = "$text. ${if (notice.spoken) words.app_sayYesOrNo else words.app_waitsOnPhone}"
        }
        val style = NotificationCompat.MessagingStyle(me)
        notice.replied?.let { style.addMessage(it, System.currentTimeMillis(), me) }
        return style.addMessage(text, System.currentTimeMillis(), sender)
    }

    /** A newer app is there: said once, without a sound, and it leads to the card of the versions. */
    fun newVersion(
        context: Context,
        words: Words,
        version: String,
    ) {
        if (!allowed(context)) return
        val notice =
            NotificationCompat
                .Builder(context, VERSIONS)
                .setSmallIcon(Shared.drawable.notice_mark)
                .setContentTitle(words.app_version_notice(version))
                .setContentText(words.app_version_noticeText)
                .setContentIntent(open(context, "#/configuracoes"))
                .setAutoCancel(true)
                .build()
        context.getSystemService(NotificationManager::class.java).notify(VERSIONS, 0, notice)
    }

    /** Takes off the notice of a request answered; what was said back to a voice stays to be heard. */
    fun answered(
        context: Context,
        tag: String,
    ) {
        val shown = context.getSystemService(NotificationManager::class.java).activeNotifications.find { it.tag == tag }
        if (shown?.notification?.extras?.getBoolean(SAID_BACK) != true) cancel(context, tag)
    }

    /** The address of the screen of a call, as in the web. */
    fun callPlace(conversationId: String) = "#/ligacao/$conversationId"

    /** The notice of a call going on, with the button that hangs it up. */
    fun ongoing(
        context: Context,
        words: Words,
        name: String,
        place: String,
    ): Notification =
        NotificationCompat
            .Builder(context, CALLS)
            .setSmallIcon(Shared.drawable.notice_mark)
            .setContentText(words.app_inCall)
            .setStyle(NotificationCompat.CallStyle.forOngoingCall(caller(name), act(context, AnswerReceiver.HANG_UP)))
            // The system takes the style of a call only with this, and it opens nothing by itself.
            .setFullScreenIntent(open(context, place), false)
            .setContentIntent(open(context, place))
            .setOngoing(true)
            .build()

    /** The call of the car, or one the system let no service hold. */
    fun calling(
        context: Context,
        words: Words,
        name: String,
    ) {
        if (!allowed(context)) return
        context.getSystemService(NotificationManager::class.java).notify(CALLS, 0, ongoing(context, words, name, "#/"))
    }

    fun hungUp(context: Context) = cancel(context, CALLS)

    /** A bot calls: it sounds until it is taken or left, and takes the screen of a locked phone. */
    fun ringing(
        context: Context,
        words: Words,
        name: String,
    ) {
        if (!allowed(context)) return
        val shown = PendingIntent.getActivity(context, 0, ring(context), PendingIntent.FLAG_IMMUTABLE)
        val answer =
            PendingIntent.getActivity(context, 1, ring(context).setAction(RingActivity.ANSWER), PendingIntent.FLAG_IMMUTABLE)
        val notice =
            NotificationCompat
                .Builder(context, RINGING)
                .setSmallIcon(Shared.drawable.notice_mark)
                .setContentText(words.call_ringing(name))
                .setStyle(
                    NotificationCompat.CallStyle.forIncomingCall(caller(name), act(context, AnswerReceiver.HANG_UP), answer),
                ).setCategory(NotificationCompat.CATEGORY_CALL)
                .setFullScreenIntent(shown, true)
                .setContentIntent(shown)
                .setOngoing(true)
                .build()
        notice.flags = notice.flags or Notification.FLAG_INSISTENT
        context.getSystemService(NotificationManager::class.java).notify(RINGING, 0, notice)
    }

    /** Stops the ringing. */
    fun rang(context: Context) = cancel(context, RINGING)

    private fun caller(name: String) = Person.Builder().setName(name).build()

    private fun ring(context: Context) = Intent(context, RingActivity::class.java)

    private fun act(
        context: Context,
        action: String,
    ): PendingIntent =
        PendingIntent.getBroadcast(
            context,
            0,
            Intent(context, AnswerReceiver::class.java).setAction(action),
            PendingIntent.FLAG_IMMUTABLE,
        )

    fun cancel(
        context: Context,
        tag: String,
    ) {
        context.getSystemService(NotificationManager::class.java).cancel(tag, 0)
        Watch.gone(context, tag)
    }

    fun forget(context: Context) = context.getSystemService(NotificationManager::class.java).cancelAll()

    fun open(
        context: Context,
        place: String,
    ): PendingIntent =
        PendingIntent.getActivity(
            context,
            place.hashCode(),
            Intent(context, MainActivity::class.java)
                .putExtra(EXTRA_PLACE, place)
                .addFlags(Intent.FLAG_ACTIVITY_CLEAR_TOP or Intent.FLAG_ACTIVITY_SINGLE_TOP),
            PendingIntent.FLAG_IMMUTABLE or PendingIntent.FLAG_UPDATE_CURRENT,
        )

    private fun intent(
        context: Context,
        notice: Notice,
    ) = Intent(context, AnswerReceiver::class.java)
        .putExtra(AnswerReceiver.APPROVAL, notice.approvalId)
        .putExtra(AnswerReceiver.TAG, notice.tag)
        .putExtra(AnswerReceiver.TITLE, notice.title)
        .putExtra(AnswerReceiver.BODY, notice.body)
        .putExtra(AnswerReceiver.PLACE, notice.place)

    /** The car writes what was said into it, so it cannot be immutable; it names its receiver. */
    private fun reply(
        context: Context,
        words: Words,
        notice: Notice,
    ): NotificationCompat.Action {
        val pending =
            PendingIntent.getBroadcast(
                context,
                "${notice.tag} reply".hashCode(),
                intent(context, notice).setAction(AnswerReceiver.REPLY),
                mutable() or PendingIntent.FLAG_UPDATE_CURRENT,
            )
        return NotificationCompat.Action
            .Builder(0, words.app_reply, pending)
            .addRemoteInput(RemoteInput.Builder(AnswerReceiver.SAID).setLabel(words.app_reply).build())
            .setSemanticAction(NotificationCompat.Action.SEMANTIC_ACTION_REPLY)
            .setShowsUserInterface(false)
            .build()
    }

    private fun mutable() = if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.S) PendingIntent.FLAG_MUTABLE else 0

    private fun read(
        context: Context,
        words: Words,
        notice: Notice,
    ): NotificationCompat.Action {
        val pending =
            PendingIntent.getBroadcast(
                context,
                "${notice.tag} read".hashCode(),
                intent(context, notice).setAction(AnswerReceiver.READ),
                PendingIntent.FLAG_IMMUTABLE or PendingIntent.FLAG_UPDATE_CURRENT,
            )
        return NotificationCompat.Action
            .Builder(0, words.app_markRead, pending)
            .setSemanticAction(NotificationCompat.Action.SEMANTIC_ACTION_MARK_AS_READ)
            .setShowsUserInterface(false)
            .build()
    }

    private fun answer(
        context: Context,
        notice: Notice,
        approvalId: String,
        answer: String,
        label: String,
    ): NotificationCompat.Action {
        val pending =
            PendingIntent.getBroadcast(
                context,
                "$approvalId $answer".hashCode(),
                intent(context, notice).putExtra(AnswerReceiver.ANSWER, answer),
                PendingIntent.FLAG_IMMUTABLE or PendingIntent.FLAG_UPDATE_CURRENT,
            )
        return NotificationCompat.Action
            .Builder(0, label, pending)
            .setAuthenticationRequired(true)
            .build()
    }
}
