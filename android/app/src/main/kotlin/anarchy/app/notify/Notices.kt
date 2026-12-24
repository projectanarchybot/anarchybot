// The notices of the system: what each says and what can be answered from it. Where the words of
// a request may be read with the device locked is the choice the person made in the system.
package anarchy.app.notify

import anarchy.app.EXTRA_PLACE
import anarchy.app.MainActivity
import anarchy.shared.contract.Request
import anarchy.shared.generated.Words
import anarchy.shared.glance.ANSWERED_FROM_OUTSIDE
import android.Manifest
import android.app.Notification
import android.app.NotificationChannel
import android.app.NotificationManager
import android.app.PendingIntent
import android.content.Context
import android.content.Intent
import android.content.pm.PackageManager
import android.os.Build
import anarchy.shared.R as Shared

private const val REQUESTS = "requests"
private const val ANSWERS = "answers"
const val OPEN_CHANNEL = "open"

class Notice(
    /** Two notices with the same tag take each other's place. */
    val tag: String,
    val title: String,
    val body: String,
    val place: String = "#/",
    /** The request its buttons answer. */
    val approvalId: String? = null,
    /** What a locked device that hides the words says in their place. */
    val locked: String? = null,
)

fun noticeOf(
    request: Request,
    name: String,
    words: Words,
) = Notice(
    tag = request.conversationId,
    title = words.wants(name, words.requestNames[request.approval.kind] ?: request.approval.kind),
    body = request.approval.command ?: request.approval.target,
    place = "#/conversa/${request.conversationId}",
    approvalId = request.approval.id.takeIf { request.approval.kind in ANSWERED_FROM_OUTSIDE },
    locked = words.app_waitsForYou(name),
)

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
                NotificationChannel(WORKING_CHANNEL, words.app_channelWorking, NotificationManager.IMPORTANCE_LOW),
            ),
        )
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
            Notification
                .Builder(context, if (notice.approvalId == null) ANSWERS else REQUESTS)
                .setSmallIcon(Shared.drawable.notice_mark)
                .setContentTitle(notice.title)
                .setContentText(notice.body)
                .setStyle(Notification.BigTextStyle().bigText(notice.body))
                .setContentIntent(open(context, notice.place))
                .setAutoCancel(true)
                .setVisibility(Notification.VISIBILITY_PRIVATE)
        notice.locked?.let {
            val hidden =
                Notification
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
    }

    fun cancel(
        context: Context,
        tag: String,
    ) = context.getSystemService(NotificationManager::class.java).cancel(tag, 0)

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

    private fun answer(
        context: Context,
        notice: Notice,
        approvalId: String,
        answer: String,
        label: String,
    ): Notification.Action {
        val intent =
            Intent(context, AnswerReceiver::class.java)
                .putExtra(AnswerReceiver.APPROVAL, approvalId)
                .putExtra(AnswerReceiver.ANSWER, answer)
                .putExtra(AnswerReceiver.TAG, notice.tag)
                .putExtra(AnswerReceiver.PLACE, notice.place)
        val pending =
            PendingIntent.getBroadcast(
                context,
                "$approvalId $answer".hashCode(),
                intent,
                PendingIntent.FLAG_IMMUTABLE or PendingIntent.FLAG_UPDATE_CURRENT,
            )
        val action = Notification.Action.Builder(null, label, pending)
        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.S) action.setAuthenticationRequired(true)
        return action.build()
    }
}
