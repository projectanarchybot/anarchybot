// What an alarm sounds and shows. The sound of the alarm goes on until it is stopped, and passes
// through "do not disturb" as the alarms of the phone do.
package anarchy.app.alarms

import anarchy.app.notify.Notices
import anarchy.shared.generated.Words
import android.app.Notification
import android.app.NotificationChannel
import android.app.NotificationManager
import android.app.PendingIntent
import android.content.Context
import android.content.Intent
import android.media.AudioAttributes
import android.media.RingtoneManager
import android.os.Build
import android.provider.Settings
import androidx.core.app.NotificationCompat
import androidx.core.net.toUri
import anarchy.shared.R as Shared

private const val CHANNEL = "alarms"
private const val ALLOW = "allow"

/** One that nobody stops goes quiet by itself. */
private const val RINGS_FOR_MS = 10 * 60 * 1000L

object Ringing {
    const val NOTICE = 4

    fun channel(words: Words) =
        NotificationChannel(CHANNEL, words.app_channelAlarms, NotificationManager.IMPORTANCE_HIGH).apply {
            val usage = AudioAttributes.Builder().setUsage(AudioAttributes.USAGE_ALARM).build()
            setSound(RingtoneManager.getDefaultUri(RingtoneManager.TYPE_ALARM), usage)
            enableVibration(true)
        }

    /** Whether an alarm would be heard: the person may turn off the notices, or those of alarms. */
    fun allowed(context: Context): Boolean {
        val manager = context.getSystemService(NotificationManager::class.java)
        return Notices.allowed(context) &&
            manager.areNotificationsEnabled() &&
            manager.getNotificationChannel(CHANNEL)?.importance != NotificationManager.IMPORTANCE_NONE
    }

    fun ring(
        context: Context,
        words: Words,
        alarm: Kept,
    ) {
        val stop =
            PendingIntent.getBroadcast(
                context,
                1,
                Intent(context, AlarmReceiver::class.java).setAction(AlarmReceiver.STOP).setData("alarm:${alarm.id}".toUri()),
                PendingIntent.FLAG_IMMUTABLE,
            )
        val notice =
            NotificationCompat
                .Builder(context, CHANNEL)
                .setSmallIcon(Shared.drawable.notice_mark)
                .setContentTitle(alarm.label)
                .setContentIntent(Notices.open(context, "#/"))
                .setCategory(NotificationCompat.CATEGORY_ALARM)
                .setVisibility(NotificationCompat.VISIBILITY_PUBLIC)
                .setDeleteIntent(stop)
                .setTimeoutAfter(RINGS_FOR_MS)
                .addAction(0, words.app_stopIt, stop)
                .build()
        notice.flags = notice.flags or Notification.FLAG_INSISTENT
        context.getSystemService(NotificationManager::class.java).notify(alarm.id, NOTICE, notice)
    }

    /** Where the system lets the app set alarms, offered when one was asked and it may not. */
    fun askToAllow(
        context: Context,
        words: Words,
    ) {
        if (Build.VERSION.SDK_INT < Build.VERSION_CODES.S) return
        val page = Intent(Settings.ACTION_REQUEST_SCHEDULE_EXACT_ALARM, "package:${context.packageName}".toUri())
        val notice =
            NotificationCompat
                .Builder(context, CHANNEL)
                .setSmallIcon(Shared.drawable.notice_mark)
                .setContentTitle(words.app_alarmAllow)
                .setContentText(words.app_alarmAllowText)
                .setContentIntent(PendingIntent.getActivity(context, 0, page, PendingIntent.FLAG_IMMUTABLE))
                .setAutoCancel(true)
                .setSilent(true)
                .build()
        context.getSystemService(NotificationManager::class.java).notify(ALLOW, NOTICE, notice)
    }
}
