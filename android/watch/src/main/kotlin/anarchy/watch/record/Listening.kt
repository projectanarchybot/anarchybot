// While the watch records a meeting or is in a call, the system is told, and shows it on the face:
// nobody is heard without it being seen.
package anarchy.watch.record

import anarchy.watch.EXTRA_PAGE
import anarchy.watch.MainActivity
import anarchy.watch.graph
import android.app.NotificationChannel
import android.app.NotificationManager
import android.app.PendingIntent
import android.app.Service
import android.content.Context
import android.content.Intent
import android.content.pm.ServiceInfo
import android.os.IBinder
import android.os.PowerManager
import androidx.core.app.NotificationCompat
import androidx.wear.ongoing.OngoingActivity
import anarchy.shared.R as Shared

private const val CHANNEL = "listening"
private const val NOTICE = 1

private const val STOP = "stop"

/** The most a meeting lasts, so that a forgotten one does not hold the watch awake for good. */
private const val MOST_MS = 4 * 3_600_000L

class Listening : Service() {
    private var awake: PowerManager.WakeLock? = null

    override fun onBind(intent: Intent?): IBinder? = null

    override fun onStartCommand(
        intent: Intent?,
        flags: Int,
        startId: Int,
    ): Int {
        if (intent?.action == STOP) {
            stopSelf(startId)
            return START_NOT_STICKY
        }
        val words = graph.words()
        getSystemService(NotificationManager::class.java)
            .createNotificationChannel(NotificationChannel(CHANNEL, words.app_channelCall, NotificationManager.IMPORTANCE_LOW))
        val heard = Intent(this, MainActivity::class.java).putExtra(EXTRA_PAGE, "heard")
        val open =
            PendingIntent.getActivity(this, 0, heard, PendingIntent.FLAG_IMMUTABLE or PendingIntent.FLAG_UPDATE_CURRENT)
        val notice =
            NotificationCompat
                .Builder(this, CHANNEL)
                .setSmallIcon(Shared.drawable.notice_mark)
                .setContentTitle(words.voice_recording)
                .setContentIntent(open)
                .setOngoing(true)
        OngoingActivity
            .Builder(this, NOTICE, notice)
            .setStaticIcon(Shared.drawable.notice_mark)
            .setTouchIntent(open)
            .build()
            .apply(this)
        startForeground(NOTICE, notice.build(), ServiceInfo.FOREGROUND_SERVICE_TYPE_MICROPHONE)
        if (awake == null) {
            awake =
                getSystemService(PowerManager::class.java)
                    .newWakeLock(PowerManager.PARTIAL_WAKE_LOCK, "anarchy:listening")
                    .apply { acquire(MOST_MS) }
        }
        return START_NOT_STICKY
    }

    override fun onDestroy() {
        awake?.takeIf { it.isHeld }?.release()
        super.onDestroy()
    }

    companion object {
        fun start(context: Context) {
            context.startForegroundService(Intent(context, Listening::class.java))
        }

        /**
         * Asked of the service itself, so that it comes after the start: one stopped before it could
         * say it is in front, as by a call refused at once, takes the app down with it.
         */
        fun stop(context: Context) {
            context.startService(Intent(context, Listening::class.java).setAction(STOP))
        }
    }
}
