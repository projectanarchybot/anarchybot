// The notices of the watch: each kind with a vibration of its own, under "Não perturbe" of the
// system, and answered from the wrist when a yes or a no is enough.
package anarchy.watch.notify

import anarchy.shared.generated.Words
import anarchy.shared.link.Paired
import anarchy.shared.link.Rung
import anarchy.shared.link.Told
import anarchy.watch.EXTRA_PLACE
import anarchy.watch.Graph
import anarchy.watch.MainActivity
import anarchy.watch.glance.Glances
import android.Manifest
import android.app.Notification
import android.app.NotificationChannel
import android.app.NotificationManager
import android.app.PendingIntent
import android.content.Context
import android.content.Intent
import android.content.pm.PackageManager
import android.os.Build
import androidx.core.app.NotificationCompat
import anarchy.shared.R as Shared

private const val REQUESTS = "requests"
private const val ANSWERS = "answers"
private const val REMINDERS = "reminders"
private const val RINGING = "ringing"

/** A ring no longer told of by then is over: the server rings for half a minute. */
const val RING_MS = 30_000L

/** In milliseconds, still and shaking in turn: twice long, once short, three times quick. */
private val OF_A_REQUEST = longArrayOf(0, 400, 200, 400)
private val OF_AN_ANSWER = longArrayOf(0, 180)
private val OF_A_REMINDER = longArrayOf(0, 120, 100, 120, 100, 120)

/** Of a call, over and over until it is taken or left. */
val OF_A_CALL = longArrayOf(0, 800, 600)

object Notices {
    fun channels(
        context: Context,
        words: Words,
    ) {
        fun channel(
            id: String,
            name: String,
            shaking: LongArray,
        ) = NotificationChannel(id, name, NotificationManager.IMPORTANCE_HIGH).apply {
            enableVibration(true)
            vibrationPattern = shaking
        }
        context.getSystemService(NotificationManager::class.java).createNotificationChannels(
            listOf(
                channel(REQUESTS, words.app_channelRequests, OF_A_REQUEST),
                channel(ANSWERS, words.app_channelAnswers, OF_AN_ANSWER),
                channel(REMINDERS, words.app_watch_channelReminders, OF_A_REMINDER),
                channel(RINGING, words.app_channelRinging, OF_A_CALL),
            ),
        )
    }

    private fun allowed(context: Context) =
        Build.VERSION.SDK_INT < Build.VERSION_CODES.TIRAMISU ||
            context.checkSelfPermission(Manifest.permission.POST_NOTIFICATIONS) == PackageManager.PERMISSION_GRANTED

    fun show(
        context: Context,
        words: Words,
        told: Told,
    ) {
        if (!allowed(context)) return
        val manager = context.getSystemService(NotificationManager::class.java)
        // The same words told again, by the phone or after a reconnection, do not shake the wrist twice.
        val before = manager.activeNotifications.find { it.tag == told.tag }?.notification
        if (before?.extras?.getCharSequence(NotificationCompat.EXTRA_TEXT)?.toString() == told.body) return
        val approvalId = told.approvalId
        val channel =
            when {
                approvalId != null -> REQUESTS
                told.place.startsWith("#/conversa/") -> ANSWERS
                else -> REMINDERS
            }
        val open =
            PendingIntent.getActivity(
                context,
                told.place.hashCode(),
                Intent(context, MainActivity::class.java).putExtra(EXTRA_PLACE, told.place),
                PendingIntent.FLAG_IMMUTABLE or PendingIntent.FLAG_UPDATE_CURRENT,
            )
        val builder =
            NotificationCompat
                .Builder(context, channel)
                .setSmallIcon(Shared.drawable.notice_mark)
                .setContentTitle(told.title)
                .setContentText(told.body)
                .setStyle(NotificationCompat.BigTextStyle().bigText(told.body))
                .setContentIntent(open)
                .setAutoCancel(true)
                // Its own on the watch: the one of the phone is not copied, and this is not sent back.
                .setLocalOnly(true)
        if (approvalId != null) {
            builder.addAction(action(context, told, approvalId, "refuse", words.app_watch_mayNot))
            builder.addAction(action(context, told, approvalId, "once", words.app_watch_may))
        }
        manager.notify(told.tag, 0, builder.build())
    }

    private fun action(
        context: Context,
        told: Told,
        approvalId: String,
        answer: String,
        label: String,
    ): NotificationCompat.Action {
        val pending =
            PendingIntent.getBroadcast(
                context,
                "$approvalId $answer".hashCode(),
                Intent(context, AnswerReceiver::class.java)
                    .putExtra(AnswerReceiver.APPROVAL, approvalId)
                    .putExtra(AnswerReceiver.ANSWER, answer)
                    .putExtra(AnswerReceiver.TAG, told.tag),
                PendingIntent.FLAG_IMMUTABLE or PendingIntent.FLAG_UPDATE_CURRENT,
            )
        return NotificationCompat.Action
            .Builder(0, label, pending)
            .setAuthenticationRequired(true)
            .build()
    }

    /** A bot calls while the watch is not looked at. A touch opens the screen that rings. */
    fun rings(
        context: Context,
        words: Words,
        rung: Rung,
    ) {
        if (!allowed(context)) return
        val open =
            PendingIntent.getActivity(context, 0, Intent(context, MainActivity::class.java), PendingIntent.FLAG_IMMUTABLE)
        val refuse =
            PendingIntent.getBroadcast(
                context,
                rung.ringing.id.hashCode(),
                Intent(context, AnswerReceiver::class.java).putExtra(AnswerReceiver.DECLINE, rung.ringing.id),
                PendingIntent.FLAG_IMMUTABLE or PendingIntent.FLAG_UPDATE_CURRENT,
            )
        // Through an activity no other app can open, since taking a call opens the microphone.
        val answer =
            PendingIntent.getActivity(
                context,
                0,
                Intent(context, TakeActivity::class.java).putExtra(TakeActivity.RING, rung.ringing.id),
                PendingIntent.FLAG_IMMUTABLE or PendingIntent.FLAG_UPDATE_CURRENT,
            )
        val notice =
            NotificationCompat
                .Builder(context, RINGING)
                .setSmallIcon(Shared.drawable.notice_mark)
                .setContentTitle(rung.name)
                .setContentText(words.app_watch_isCalling)
                .setCategory(NotificationCompat.CATEGORY_CALL)
                .setContentIntent(open)
                .addAction(NotificationCompat.Action.Builder(0, words.call_notNow, refuse).build())
                .addAction(
                    NotificationCompat.Action
                        .Builder(0, words.call_answer, answer)
                        .setAuthenticationRequired(true)
                        .build(),
                ).setAutoCancel(true)
                .setLocalOnly(true)
                .setTimeoutAfter(RING_MS)
                .build()
        notice.flags = notice.flags or Notification.FLAG_INSISTENT
        context.getSystemService(NotificationManager::class.java).notify(RINGING, 0, notice)
    }

    fun rang(context: Context) = cancel(context, RINGING)

    fun cancel(
        context: Context,
        tag: String,
    ) = context.getSystemService(NotificationManager::class.java).cancel(tag, 0)

    fun forget(context: Context) = context.getSystemService(NotificationManager::class.java).cancelAll()
}

/** Answers a request, and takes its notice off the watch and off the phone. */
fun Graph.answer(
    approvalId: String,
    answer: String,
    tag: String,
    done: (refused: Boolean) -> Unit = {},
) {
    tell { answer(approvalId, answer) { reason -> done(reason != null) } }
    Notices.cancel(context, tag)
    Glances.answered(context, tag)
    Paired.send(context, Paired.ANSWERED, tag.encodeToByteArray())
}
