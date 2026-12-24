// One thing of the day, with what can be done to it from the wrist.
package anarchy.watch.screens

import anarchy.shared.contract.Commands
import anarchy.shared.contract.Item
import anarchy.shared.generated.Words
import anarchy.shared.look.Icon
import anarchy.shared.look.LocalWords
import anarchy.shared.look.named
import anarchy.shared.things.Understood
import anarchy.shared.things.missingFor
import anarchy.shared.things.shoppingList
import anarchy.shared.things.things
import anarchy.watch.data.billLine
import anarchy.watch.data.dayName
import anarchy.watch.data.doses
import anarchy.watch.data.due
import anarchy.watch.data.field
import anarchy.watch.data.look
import anarchy.watch.data.marked
import anarchy.watch.data.thisWeek
import anarchy.watch.data.time
import anarchy.watch.data.today
import anarchy.watch.ui.Both
import anarchy.watch.ui.Colors
import anarchy.watch.ui.Pill
import anarchy.watch.ui.Ring
import anarchy.watch.ui.Screen
import anarchy.watch.ui.Small
import anarchy.watch.ui.Strong
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.ui.unit.dp
import kotlinx.serialization.json.buildJsonObject
import kotlinx.serialization.json.put
import java.time.LocalDate
import java.time.LocalDateTime
import java.time.LocalTime
import java.time.format.DateTimeFormatter

private const val SNOOZE_MINUTES = 10L
private const val SOON_MINUTES = 120L
private const val MINUTE_MS = 60_000L
private val TOMORROW_MORNING = LocalTime.of(9, 0)
private val REMIND = DateTimeFormatter.ofPattern("yyyy-MM-dd'T'HH:mm")

/** What is said of a thing: the large words and the small ones under them. */
private fun said(
    item: Item,
    words: Words,
    now: Long,
): Pair<String, String?> {
    val minutes = item.dueAt?.let { (it - now + MINUTE_MS - 1) / MINUTE_MS }
    return when (item.kind) {
        "medicine" -> item.title to listOfNotNull(item.doses().firstOrNull(), item.field("dose")).joinToString(", ")
        "bill" -> item.title to billLine(item, words)
        "parcel" -> {
            val state = item.field("last_state")
            if (item.day == today()) {
                // Under a title that names no parcel, what is said of it names it.
                val told = state?.let { "${item.title} ${it.replaceFirstChar(Char::lowercaseChar)}" }
                words.app_watch_arrivesToday to (told ?: item.title)
            } else {
                item.title to state
            }
        }
        "meal" -> {
            val title = if (item.day == today()) words.app_todayAt(item.title.replaceFirstChar(Char::lowercaseChar)) else item.title
            title to null
        }
        "contact" -> words.app_watch_birthdayToday(item.title) to null
        "appointment" -> {
            val title =
                if (minutes != null && minutes in 1..SOON_MINUTES) {
                    words.app_watch_inMinutes(item.title, minutes.toInt())
                } else {
                    item.title
                }
            val at = item.dueAt?.let(::time) ?: item.day?.let(::dayName)
            title to listOfNotNull(at, item.field("where")).joinToString(", ")
        }
        else -> item.title to (item.dueAt?.let(::time) ?: due(item, words))
    }
}

/** Told again at `at`, which the server keeps to the minute. */
private fun Here.later(
    item: Item,
    at: LocalDateTime,
) {
    val changed =
        buildJsonObject {
            put("id", item.id)
            put("version", item.version)
            put("remind", at.format(REMIND))
        }
    change(Commands.saveItem(changed))
    pages.back()
}

@Composable
fun Here.Thing(id: String) {
    val w = LocalWords.current
    val item = graph.day.items.find { it.id == id }
    LaunchedEffect(item == null) { if (item == null) pages.back() }
    if (item == null) return

    fun finish(at: String? = null) {
        graph.day.change(id) { it.copy(doneAt = System.currentTimeMillis()) }
        change(Commands.finishItem(id, true, at))
        pages.back()
    }

    val (icon, tone) = look(item.kind)
    Screen(gap = 9.dp) {
        if (item.kind == "habit") {
            Habit(item)
            return@Screen
        }
        Icon(icon, Colors.named(tone), size = 46.dp, lit = true)
        val (title, sub) = said(item, w, rememberNow())
        Strong(title)
        val missing = if (item.kind == "meal") missingAtHome() else emptyList()
        val lacks = missing.takeIf { it.isNotEmpty() }?.let { w.app_missing(it.joinToString(", ").lowercase()) }
        (lacks ?: sub)?.takeIf { it.isNotEmpty() }?.let { Small(it) }
        if (missing.isNotEmpty()) {
            Pill(w.app_addToList, strong = true, width = 140.dp) {
                val list = shoppingList(graph.day.items.filter { it.kind == "entry" }, w)
                keep(Understood.Entries(missing, list).things(list, { null }, spoken = false))
                pages.back()
            }
        }
        when (item.kind) {
            "medicine" ->
                Both {
                    Pill(w.app_watch_in10, width = 112.dp) { later(item, LocalDateTime.now().plusMinutes(SNOOZE_MINUTES)) }
                    Pill(w.app_watch_taken, strong = true, width = 96.dp) { finish(item.doses().firstOrNull()) }
                }
            "reminder" ->
                Both {
                    Pill(w.app_watch_in10, width = 112.dp) { later(item, LocalDateTime.now().plusMinutes(SNOOZE_MINUTES)) }
                    Pill(w.app_watch_didIt, strong = true, width = 96.dp) { finish() }
                }
            "bill", "upkeep" ->
                Both {
                    Pill(w.app_watch_later, width = 112.dp) { later(item, LocalDate.now().plusDays(1).atTime(TOMORROW_MORNING)) }
                    Pill(if (item.kind == "bill") w.app_watch_paid else w.app_watch_didIt, strong = true, width = 106.dp) { finish() }
                }
        }
    }
}

/** What the menu of the week lacks, neither on the list nor marked there. */
private fun Here.missingAtHome(): List<String> {
    val items = graph.day.items
    return missingFor(items.filter { it.kind == "meal" }, items.filter { it.kind == "entry" }, LocalDate.now())
}

/** A habit counts once a day: the ring is the days of this week it was done. */
@Composable
private fun Here.Habit(item: Item) {
    val w = LocalWords.current
    val wanted = item.field("per_week")?.toIntOrNull()?.coerceAtLeast(1) ?: 1
    val done = item.thisWeek()
    Ring(done.toFloat() / wanted, Colors.blue, 158.dp) {
        Strong(w.app_watch_ofCount(done, wanted), 30f, 38f)
        Small(item.title)
    }
    Pill(w.app_watch_oneMore, strong = true, width = 116.dp, enabled = !item.marked()) { change(Commands.finishItem(item.id, true)) }
}
