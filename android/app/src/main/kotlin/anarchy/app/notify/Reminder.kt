// The reminders of a phone where nothing delivers notices. The server tells a reminder by push only,
// so with the link kept open the next one is left with the clock of the system.
package anarchy.app.notify

import anarchy.app.graph
import anarchy.shared.contract.Item
import android.app.AlarmManager
import android.app.PendingIntent
import android.content.BroadcastReceiver
import android.content.Context
import android.content.Intent

private const val AT = "at"

class Reminder : BroadcastReceiver() {
    override fun onReceive(
        context: Context,
        intent: Intent,
    ) {
        val graph = context.graph
        // The clock of the system forgets when the device starts again: the link kept open, which
        // leaves the reminders with it, starts again too, without waiting for the app to be opened.
        if (intent.action == Intent.ACTION_BOOT_COMPLETED) {
            if (graph.choices.keepOpen && graph.session != null) Alive.start(context)
            return
        }
        val at = intent.getLongExtra(AT, 0)
        // What was kept on the device: it is read before the link is up, and works without it.
        val items =
            graph.session
                ?.state
                ?.value
                ?.things("ahead")
                .orEmpty()
        items
            .filter { it.remindAt == at && it.doneAt == null }
            .forEach { Notices.show(context, graph.words(), Notice(it.id, it.title, it.text)) }
        remindNext(context, items, at)
    }
}

/** Leaves the clock with the first reminder after `after`, or with none. */
fun remindNext(
    context: Context,
    items: List<Item>,
    after: Long,
) {
    val next =
        items
            .filter { it.doneAt == null }
            .mapNotNull { it.remindAt }
            .filter { it > after }
            .minOrNull()
    val pending =
        PendingIntent.getBroadcast(
            context,
            0,
            Intent(context, Reminder::class.java).putExtra(AT, next ?: 0L),
            PendingIntent.FLAG_IMMUTABLE or PendingIntent.FLAG_UPDATE_CURRENT,
        )
    val alarms = context.getSystemService(AlarmManager::class.java)
    // Not to the second, which would need a permission of its own.
    if (next == null) alarms.cancel(pending) else alarms.setAndAllowWhileIdle(AlarmManager.RTC_WAKEUP, next, pending)
}
