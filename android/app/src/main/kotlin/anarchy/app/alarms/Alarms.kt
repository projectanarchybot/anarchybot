// The alarms and timers the bots set: left with the clock of the system, which rings with the app
// closed, and kept here so that they can be listed, taken away and left again after a restart.
package anarchy.app.alarms

import anarchy.app.MainActivity
import anarchy.shared.contract.Alarm
import anarchy.shared.contract.AlarmAsk
import anarchy.shared.contract.Wire
import anarchy.shared.generated.Words
import android.app.AlarmManager
import android.app.NotificationManager
import android.app.PendingIntent
import android.content.Context
import android.content.Intent
import android.os.Build
import androidx.core.content.edit
import androidx.core.net.toUri
import kotlinx.serialization.Serializable
import kotlinx.serialization.builtins.ListSerializer
import java.time.Instant
import java.time.LocalDate
import java.time.LocalDateTime
import java.time.LocalTime
import java.time.ZoneId
import java.time.format.DateTimeFormatter

/** As many as the phone keeps. */
private const val MOST = 50

/** One whose time went by longer ago than this, with the phone off, rings no more. */
private const val STALE_MS = 60 * 60 * 1000L
private const val ID_LENGTH = 8
private const val ALARMS = "alarms"

/** What was done with an ask. `problem` says why nothing was, by the names of the server. */
class Done(
    val alarms: List<Alarm> = emptyList(),
    val problem: String? = null,
)

/** An alarm as it is kept. `local` is absent for a timer, which counts and follows no clock. */
@Serializable
data class Kept(
    val id: String,
    val at: Long,
    val local: String? = null,
    val label: String,
) {
    fun told(zone: ZoneId) =
        Alarm(
            id,
            DateTimeFormatter.ofPattern("yyyy-MM-dd HH:mm").format(Instant.ofEpochMilli(at).atZone(zone)),
            label,
        )
}

object Alarms {
    private val list = ListSerializer(Kept.serializer())

    private fun kept(context: Context) = context.getSharedPreferences(ALARMS, Context.MODE_PRIVATE)

    /** Those still to ring, the first first. */
    @Synchronized
    fun all(context: Context): List<Kept> =
        kept(context)
            .getString(ALARMS, null)
            ?.let { runCatching { Wire.decodeFromString(list, it) }.getOrNull() }
            .orEmpty()
            .sortedBy { it.at }

    private fun keep(
        context: Context,
        alarms: List<Kept>,
    ) = kept(context).edit { putString(ALARMS, Wire.encodeToString(list, alarms)) }

    @Synchronized
    fun answer(
        context: Context,
        words: Words,
        ask: AlarmAsk,
    ): Done {
        val zone = ZoneId.systemDefault()
        return when (ask.what) {
            "set" -> set(context, words, ask, zone)
            "list" -> Done(all(context).map { it.told(zone) })
            else -> {
                val found = all(context).find { it.id == ask.alarm } ?: return Done(problem = "missing")
                remove(context, found.id)
                Done(listOf(found.told(zone)))
            }
        }
    }

    private fun set(
        context: Context,
        words: Words,
        ask: AlarmAsk,
        zone: ZoneId,
    ): Done {
        if (!Ringing.allowed(context)) return Done(problem = "notices")
        if (!exact(context)) {
            Ringing.askToAllow(context, words)
            return Done(problem = "permission")
        }
        val now = System.currentTimeMillis()
        // The same ask heard twice sets the same one, over itself.
        val id = ask.id.take(ID_LENGTH)
        val label = ask.label.ifBlank { words.app_alarm }
        val set =
            ask.minutes?.let { Kept(id, now + it * 60_000L, null, label) }
                ?: run {
                    val local = whenIs(ask.at, LocalDateTime.now(zone)) ?: return Done(problem = "invalid")
                    Kept(id, local.atZone(zone).toInstant().toEpochMilli(), local.toString(), label)
                }
        if (set.at <= now) return Done(problem = "past")
        val others = all(context).filter { it.id != id }
        if (others.size >= MOST) return Done(problem = "full")
        keep(context, others + set)
        leave(context, set)
        return Done(listOf(set.told(zone)))
    }

    /** `HH:MM` is the next time the clock says so. */
    private fun whenIs(
        at: String?,
        now: LocalDateTime,
    ): LocalDateTime? =
        runCatching {
            val text = requireNotNull(at)
            if ('T' in text) return@runCatching LocalDateTime.parse(text)
            val today = LocalDate.from(now).atTime(LocalTime.parse(text))
            if (today.isAfter(now)) today else today.plusDays(1)
        }.getOrNull()

    fun exact(context: Context) =
        Build.VERSION.SDK_INT < Build.VERSION_CODES.S ||
            context.getSystemService(AlarmManager::class.java).canScheduleExactAlarms()

    @Synchronized
    fun remove(
        context: Context,
        id: String,
    ) {
        keep(context, all(context).filter { it.id != id })
        context.getSystemService(AlarmManager::class.java).cancel(ringing(context, id))
        context.getSystemService(NotificationManager::class.java).cancel(id, Ringing.NOTICE)
    }

    /** Leaving the server takes its alarms with it. */
    @Synchronized
    fun forget(context: Context) = all(context).forEach { remove(context, it.id) }

    /** The one that rings now is no longer one to come. */
    @Synchronized
    fun rang(
        context: Context,
        id: String,
    ): Kept? {
        val all = all(context)
        keep(context, all.filter { it.id != id })
        return all.find { it.id == id }
    }

    /**
     * Leaves them all with the clock again: it forgets when the phone starts again or the person
     * takes the permission back and gives it, and one set for a time of day follows the zone.
     */
    @Synchronized
    fun again(context: Context) {
        if (!exact(context)) return
        val zone = ZoneId.systemDefault()
        val now = System.currentTimeMillis()
        val alarms =
            all(context).mapNotNull { set ->
                val at =
                    set.local?.let {
                        LocalDateTime
                            .parse(it)
                            .atZone(zone)
                            .toInstant()
                            .toEpochMilli()
                    } ?: set.at
                set.copy(at = at).takeIf { at > now - STALE_MS }
            }
        keep(context, alarms)
        alarms.forEach { leave(context, it) }
    }

    private fun leave(
        context: Context,
        set: Kept,
    ) {
        val show =
            PendingIntent.getActivity(
                context,
                0,
                Intent(context, MainActivity::class.java),
                PendingIntent.FLAG_IMMUTABLE,
            )
        // The clock of the system counts it as an alarm of the person: exact, and also while the phone sleeps.
        context
            .getSystemService(AlarmManager::class.java)
            .setAlarmClock(AlarmManager.AlarmClockInfo(set.at, show), ringing(context, set.id))
    }

    /** The address tells one alarm from another to the system. */
    private fun ringing(
        context: Context,
        id: String,
    ): PendingIntent =
        PendingIntent.getBroadcast(
            context,
            0,
            Intent(context, AlarmReceiver::class.java).setAction(AlarmReceiver.RING).setData("alarm:$id".toUri()),
            PendingIntent.FLAG_IMMUTABLE,
        )
}
