// The news the widgets get: what was pressed is taken to the server and what they show is read
// again, when something changed, and once an hour as a net. No connection is kept for them.
package anarchy.app.widgets

import anarchy.app.graph
import anarchy.shared.contract.Agenda
import anarchy.shared.contract.Command
import anarchy.shared.contract.Commands
import anarchy.shared.contract.Frame
import anarchy.shared.contract.Home
import anarchy.shared.contract.Item
import anarchy.shared.contract.Listed
import anarchy.shared.contract.PAGE_OF_THINGS
import anarchy.shared.contract.Piece
import anarchy.shared.contract.Routine
import anarchy.shared.contract.WeekNumber
import anarchy.shared.contract.Wire
import anarchy.shared.glance.Deed
import anarchy.shared.glance.Fetched
import anarchy.shared.glance.Glance
import anarchy.shared.glance.Pending
import anarchy.shared.glance.Spent
import anarchy.shared.glance.mondayOf
import anarchy.shared.link.LinkState
import anarchy.shared.link.UNANSWERED
import anarchy.shared.state.Session
import android.content.Context
import androidx.work.Constraints
import androidx.work.CoroutineWorker
import androidx.work.ExistingPeriodicWorkPolicy
import androidx.work.ExistingWorkPolicy
import androidx.work.NetworkType
import androidx.work.OneTimeWorkRequestBuilder
import androidx.work.PeriodicWorkRequestBuilder
import androidx.work.WorkManager
import androidx.work.WorkerParameters
import kotlinx.coroutines.flow.first
import kotlinx.coroutines.suspendCancellableCoroutine
import kotlinx.coroutines.sync.Mutex
import kotlinx.coroutines.sync.withLock
import kotlinx.coroutines.withContext
import kotlinx.coroutines.withTimeoutOrNull
import kotlinx.serialization.builtins.ListSerializer
import kotlinx.serialization.json.JsonArray
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.buildJsonObject
import kotlinx.serialization.json.put
import java.time.Duration
import java.time.LocalDate
import java.time.YearMonth
import java.time.ZoneId
import java.time.ZonedDateTime
import java.util.UUID
import java.util.concurrent.TimeUnit
import kotlin.coroutines.resume

private const val PATIENCE_MS = 8_000L
private const val EVERY_HOURS = 1L
private const val DAY_MS = 24 * 60 * 60 * 1000L
private const val AGENDA_DAYS = 7L

/** When a bill put off is told of again. */
private const val LATER_AT = "T09:00"
private const val NET = "widgets"
private const val SOON = "widgets soon"
private const val DAY = "widgets day"

private val one = Mutex()

private val connected = Constraints.Builder().setRequiredNetworkType(NetworkType.CONNECTED).build()

object Looks {
    fun schedule(context: Context) {
        val request = PeriodicWorkRequestBuilder<Look>(EVERY_HOURS, TimeUnit.HOURS).setConstraints(connected).build()
        WorkManager.getInstance(context).enqueueUniquePeriodicWork(NET, ExistingPeriodicWorkPolicy.KEEP, request)
        atMidnight(context, ExistingWorkPolicy.KEEP)
    }

    /** What is of yesterday stops being said as of today, with or without a network. */
    fun atMidnight(
        context: Context,
        policy: ExistingWorkPolicy,
    ) {
        val now = ZonedDateTime.now()
        val next = now.toLocalDate().plusDays(1).atStartOfDay(now.zone)
        val request = OneTimeWorkRequestBuilder<Turn>().setInitialDelay(Duration.between(now, next)).build()
        WorkManager.getInstance(context).enqueueUniqueWork(DAY, policy, request)
    }

    fun end(context: Context) {
        WorkManager.getInstance(context).cancelUniqueWork(NET)
        WorkManager.getInstance(context).cancelUniqueWork(DAY)
    }

    /** As soon as there is a network. */
    fun soon(context: Context) {
        val request = OneTimeWorkRequestBuilder<Look>().setConstraints(connected).build()
        WorkManager.getInstance(context).enqueueUniqueWork(SOON, ExistingWorkPolicy.REPLACE, request)
    }

    /** Takes what was pressed and reads again what is shown. False when the server was not reached. */
    suspend fun now(context: Context): Boolean {
        val graph = context.graph
        return withContext(graph.scope.coroutineContext) {
            one.withLock {
                val session = graph.session ?: return@withLock true
                if (placed(context).isEmpty() && graph.shelf.pending.isEmpty()) return@withLock true
                val letGo = graph.hold()
                try {
                    val state =
                        withTimeoutOrNull(PATIENCE_MS) {
                            session.state.first { it.link == LinkState.Online || it.link == LinkState.SignedOut }
                        }
                    when (state?.link) {
                        LinkState.Online -> {
                            look(context, session)
                        }

                        LinkState.SignedOut -> {
                            graph.shelf.forget()
                            redraw(context)
                        }

                        else -> {
                            return@withLock false
                        }
                    }
                    true
                } finally {
                    letGo()
                }
            }
        }
    }

    private suspend fun look(
        context: Context,
        session: Session,
    ) {
        val shelf = context.graph.shelf
        val me = session.state.value.me
        val now = System.currentTimeMillis()
        val mine = shelf.pending.filter { it.server == session.server.origin && it.person == me }
        val settled = mutableListOf<Pending>()
        // What is of another server or person, or too old to still be meant, is let go.
        settled += shelf.pending.filter { it !in mine || now - it.made > DAY_MS }
        for (pending in mine - settled.toSet()) {
            if (session.deliver(pending)) settled += pending
        }
        val fetched = session.read(context, me)
        if (fetched != null) {
            shelf.fetched = fetched
            // Let go only now, so that what was pressed does not flicker back.
            shelf.settle(settled)
        }
        redraw(context)
    }
}

private suspend fun Session.reply(
    command: Command,
    once: Boolean = false,
): Frame.Reply? =
    withTimeoutOrNull(PATIENCE_MS) {
        suspendCancellableCoroutine { waiting ->
            val done = { reply: Frame.Reply -> if (waiting.isActive) waiting.resume(reply) }
            if (once) askOnce(command, done) else ask(command, done)
        }
    }

/** True once the server has said yes or no: the widget then shows what the server holds. */
private suspend fun Session.deliver(pending: Pending): Boolean {
    val act = pending.act
    val zone = ZoneId.systemDefault()
    val commands =
        when (act.deed) {
            Deed.Done -> {
                listOf(Commands.finishItem(act.target, true, act.at))
            }

            Deed.Undone -> {
                listOf(Commands.finishItem(act.target, false, act.at))
            }

            Deed.Later -> {
                val tomorrow = LocalDate.now(zone).plusDays(1)
                val change =
                    buildJsonObject {
                        put("id", act.target)
                        put("version", act.version)
                        put("remind", "$tomorrow$LATER_AT")
                    }
                listOf(Commands.saveItem(change))
            }

            // The id of each line comes out of the press, so that sending it again makes nothing new.
            Deed.Add -> {
                act.title.lines().map { line ->
                    val id = UUID.nameUUIDFromBytes("${pending.server} ${act.key} $line ${pending.made}".toByteArray())
                    Commands.saveItem(
                        buildJsonObject {
                            put("id", id.toString().replace("-", ""))
                            put("kind", act.kind)
                            put("list", act.list)
                            put("title", line)
                            put("version", 0)
                        },
                    )
                }
            }

            Deed.Yes -> {
                val reply = reply(Commands.answer(act.target, "once"), once = true) ?: return false
                return reply.reason != UNANSWERED
            }
        }
    // A task or a bill that comes back moves on each time it is finished: only as it was when pressed.
    if (act.deed == Deed.Done && act.kind in setOf("task", "bill")) {
        val current = items(act.kind, done = false) ?: return false
        if (current.none { it.id == act.target && it.version == act.version }) return true
    }
    return commands.all { reply(it) != null }
}

private suspend fun Session.items(
    kind: String,
    done: Boolean? = null,
    doneSince: Long? = null,
): List<Item>? {
    val reply = reply(Commands.items(0, done = done, doneSince = doneSince, kind = kind)) ?: return null
    val items = reply.body["items"] ?: return null
    return Wire.decodeFromJsonElement(ListSerializer(Item.serializer()), items).take(PAGE_OF_THINGS)
}

/** The summaries there are to hear; none where the server cannot speak. */
private suspend fun Session.summaries(language: String): List<Piece>? =
    withTimeoutOrNull(PATIENCE_MS) {
        suspendCancellableCoroutine { waiting ->
            listening(language) { listening ->
                val summary = listening?.takeIf { it.voice }?.groups?.find { it.kind == "summary" }
                if (waiting.isActive) waiting.resume(listening?.let { summary?.pieces.orEmpty() })
            }
        }
    }

/** Everything the widgets on the screens read. Nothing when any of it did not come. */
private suspend fun Session.read(
    context: Context,
    me: String,
): Fetched? {
    val shown = placed(context)
    val zone = ZoneId.systemDefault()
    val today = LocalDate.now(zone)
    val monday = mondayOf(today)
    val items =
        shown.flatMap { it.reads }.distinct().associateWith { kind ->
            when (kind) {
                // Marked ones of the list of shopping stay on it.
                "entry" -> {
                    items(kind) ?: return null
                }

                "task" -> {
                    val open = items(kind, done = false) ?: return null
                    val since = monday.atStartOfDay(zone).toInstant().toEpochMilli()
                    open + (items(kind, done = true, doneSince = since) ?: return null)
                }

                else -> {
                    items(kind, done = false) ?: return null
                }
            }
        }
    var spent: Spent? = null
    if (Glance.Money in shown) {
        val month = YearMonth.from(today).toString()
        val reply = reply(Commands.money(month)) ?: return null
        val months = (reply.body["money"] as? JsonObject)?.get("months") as? JsonArray ?: return null
        // The first, as on the page; a month with nothing spent has none.
        val first = months.firstOrNull()?.let { Wire.decodeFromJsonElement(Spent.serializer(), it) }
        spent = (first ?: Spent()).copy(month = month)
    }
    var week: List<WeekNumber>? = null
    if (Glance.Week in shown) {
        val reply = reply(Commands.home()) ?: return null
        val body = reply.body["home"] ?: return null
        week = Wire.decodeFromJsonElement(Home.serializer(), body).week
    }
    var routines: List<Routine>? = null
    var heard = emptyList<Piece>()
    if (Glance.Morning in shown) {
        val reply = reply(Commands.routines()) ?: return null
        val body = reply.body["routines"] ?: return null
        routines = Wire.decodeFromJsonElement(Listed.serializer(Routine.serializer()), body).list
        heard = summaries(context.graph.spoken()) ?: return null
    }
    var agenda = Agenda()
    if (shown.any { it.readsAgenda }) {
        val reply = reply(Commands.agenda("$today", "${today.plusDays(AGENDA_DAYS)}")) ?: return null
        val body = reply.body["agenda"] ?: return null
        agenda = Wire.decodeFromJsonElement(Agenda.serializer(), body)
    }
    return Fetched(server.origin, me, items, agenda, System.currentTimeMillis(), spent, week, routines, heard)
}

class Look(
    context: Context,
    parameters: WorkerParameters,
) : CoroutineWorker(context, parameters) {
    override suspend fun doWork(): Result = if (Looks.now(applicationContext)) Result.success() else Result.retry()
}

/** The day turned: what is kept is drawn again, and the next turn is waited for. */
class Turn(
    context: Context,
    parameters: WorkerParameters,
) : CoroutineWorker(context, parameters) {
    override suspend fun doWork(): Result {
        redraw(applicationContext)
        // After this one, which is still running.
        Looks.atMidnight(applicationContext, ExistingWorkPolicy.APPEND_OR_REPLACE)
        return Result.success()
    }
}
