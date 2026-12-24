// The call of the phone: a service that lives only while it goes on, with the notice the system
// shows it by, and the screen put out while the phone is at the ear.
package anarchy.app.call

import anarchy.app.graph
import anarchy.app.notify.Notices
import android.app.Service
import android.content.Intent
import android.content.pm.ServiceInfo
import android.os.Build
import android.os.IBinder
import android.os.PowerManager
import androidx.core.content.ContextCompat
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.Job
import kotlinx.coroutines.cancel
import kotlinx.coroutines.flow.distinctUntilChanged
import kotlinx.coroutines.flow.map
import kotlinx.coroutines.launch

/** The notice of the connection kept open is the first. */
private const val ID = 2

object PhoneStanding : Standing {
    override fun ringing(call: LiveCall) = Notices.ringing(call.context, call.context.graph.words(), call.name)

    override fun up(call: LiveCall) {
        Notices.rang(call.context)
        try {
            ContextCompat.startForegroundService(call.context, Intent(call.context, CallService::class.java))
        } catch (_: IllegalStateException) {
            // Refused to an app that is not seen: the notice alone still hangs it up.
            Notices.calling(call.context, call.context.graph.words(), call.name)
        }
    }

    /** The service sees by itself that the call is over. */
    override fun down(call: LiveCall) {
        Notices.rang(call.context)
        Notices.hungUp(call.context)
    }
}

class CallService : Service() {
    private val scope = CoroutineScope(Dispatchers.Main)
    private var watching: Job? = null
    private var near: PowerManager.WakeLock? = null

    override fun onBind(intent: Intent?): IBinder? = null

    override fun onStartCommand(
        intent: Intent?,
        flags: Int,
        startId: Int,
    ): Int {
        val call = graph.call
        // One that was started is shown, even when the call is already over.
        show(Notices.ongoing(this, graph.words(), call?.name.orEmpty(), call?.let { Notices.callPlace(it.conversationId) } ?: "#/"))
        watching?.cancel()
        if (call == null) {
            stopSelf()
        } else {
            watching =
                scope.launch {
                    call.view.map { it.over to (it.earpiece && !it.showing) }.distinctUntilChanged().collect { (over, atTheEar) ->
                        putOut(atTheEar && !over)
                        if (over) stopSelf()
                    }
                }
        }
        return START_NOT_STICKY
    }

    private fun show(notice: android.app.Notification) {
        when {
            Build.VERSION.SDK_INT >= Build.VERSION_CODES.R -> {
                try {
                    startForeground(
                        ID,
                        notice,
                        ServiceInfo.FOREGROUND_SERVICE_TYPE_PHONE_CALL or ServiceInfo.FOREGROUND_SERVICE_TYPE_MICROPHONE,
                    )
                } catch (_: SecurityException) {
                    // The microphone kind is refused to a service begun while the app is not seen.
                    startForeground(ID, notice, ServiceInfo.FOREGROUND_SERVICE_TYPE_PHONE_CALL)
                }
            }

            Build.VERSION.SDK_INT >= Build.VERSION_CODES.Q -> {
                startForeground(ID, notice, ServiceInfo.FOREGROUND_SERVICE_TYPE_PHONE_CALL)
            }

            else -> {
                startForeground(ID, notice)
            }
        }
    }

    private fun putOut(on: Boolean) {
        val power = getSystemService(PowerManager::class.java)
        if (!power.isWakeLockLevelSupported(PowerManager.PROXIMITY_SCREEN_OFF_WAKE_LOCK)) return
        val lock =
            near ?: power.newWakeLock(PowerManager.PROXIMITY_SCREEN_OFF_WAKE_LOCK, "anarchy:call").also { near = it }
        if (on && !lock.isHeld) {
            // No call lasts longer than this: the server ends it before.
            lock.acquire(LONGEST_MS)
        } else if (!on && lock.isHeld) {
            lock.release()
        }
    }

    override fun onDestroy() {
        putOut(false)
        scope.cancel()
        super.onDestroy()
    }

    private companion object {
        const val LONGEST_MS = 3 * 60 * 60_000L
    }
}
