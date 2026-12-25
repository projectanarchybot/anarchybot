// The clock of the system reaching an alarm, its "Parar", and what makes the clock forget them.
package anarchy.app.alarms

import anarchy.app.graph
import android.content.BroadcastReceiver
import android.content.Context
import android.content.Intent

/** Not exported: the system and what the app put on the screen alone reach it. */
class AlarmReceiver : BroadcastReceiver() {
    override fun onReceive(
        context: Context,
        intent: Intent,
    ) {
        val id = intent.data?.schemeSpecificPart
        when (intent.action) {
            RING -> {
                val alarm = id?.let { Alarms.rang(context, it) } ?: return
                Ringing.ring(context, context.graph.words(), alarm)
            }
            STOP -> id?.let { Alarms.remove(context, it) }
            // Started again, updated, allowed again, or in another zone.
            else -> Alarms.again(context)
        }
    }

    companion object {
        const val RING = "anarchy.alarm.RING"
        const val STOP = "anarchy.alarm.STOP"
    }
}
