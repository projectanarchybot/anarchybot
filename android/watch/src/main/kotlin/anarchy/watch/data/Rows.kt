// The rows of today: what the screen of the day and the card of the face both show.
package anarchy.watch.data

import anarchy.shared.contract.CalendarEvent
import anarchy.shared.contract.Item
import anarchy.shared.generated.Art
import anarchy.shared.generated.Icons
import anarchy.shared.generated.Words
import anarchy.watch.Page
import java.text.NumberFormat
import java.time.LocalDate
import java.util.Currency

/** The icon and the colour of each kind of thing, as the web draws it. */
fun look(kind: String): Pair<Art, String> =
    when (kind) {
        "appointment" -> Icons.calendar to "red"
        "medicine" -> Icons.pill to "red"
        "bill", "subscription" -> Icons.wallet to "green"
        "expense" -> Icons.receipt to "green"
        "parcel" -> Icons.`package` to "orange"
        "upkeep" -> Icons.wrench to "orange"
        "meal" -> Icons.utensils to "pink"
        "contact" -> Icons.gift to "pink"
        "habit" -> Icons.listChecks to "blue"
        "entry" -> Icons.shoppingBasket to "orange"
        "task" -> Icons.listChecks to "blue"
        else -> Icons.alarmClock to "blue"
    }

fun money(item: Item): String? = item.amount()?.let { (cents, currency) -> money(cents, currency) }

fun money(
    cents: Long,
    currency: String,
): String {
    val format = NumberFormat.getCurrencyInstance()
    runCatching { Currency.getInstance(currency) }.getOrNull()?.let { format.currency = it }
    return format.format(cents / 100.0)
}

/** The money of a bill and when it is due, in one line. */
fun billLine(
    item: Item,
    words: Words,
): String {
    val money = money(item)
    val due = due(item, words)
    return listOfNotNull(money, if (money == null) due else due?.replaceFirstChar(Char::lowercaseChar)).joinToString(", ")
}

/** When a thing with a day is due, as said of it. */
fun due(
    item: Item,
    words: Words,
    day: String = today(),
): String? {
    val of = item.day ?: return null
    return when {
        of == day -> words.app_watch_dueToday
        of < day -> {
            val yesterday = LocalDate.parse(day).minusDays(1).toString()
            words.app_watch_wasDueOn(if (of == yesterday) words.yesterday else dayName(of))
        }
        else -> words.app_watch_dueOn(dayName(of))
    }
}

class Row(
    val title: String,
    val sub: String?,
    val kind: String,
    val page: Page?,
)

private fun rowOf(
    item: Item,
    words: Words,
): Row {
    val sub =
        when (item.kind) {
            "medicine" -> listOfNotNull(item.doses().firstOrNull(), item.field("dose")).joinToString(", ")
            "bill" -> billLine(item, words)
            "parcel" -> item.field("last_state")
            "habit" -> words.app_watch_ofCount(item.thisWeek(), item.field("per_week")?.toIntOrNull() ?: 1)
            "contact" -> words.app_watch_birthdayToday(item.title)
            "reminder" -> item.dueAt?.let(::time)
            // A dinner is not due.
            "meal" -> null
            else -> due(item, words)
        }
    return Row(item.title, sub, item.kind, Page.Thing(item.id))
}

fun dayRows(
    items: List<Item>,
    events: List<CalendarEvent>,
    words: Words,
): List<Row> {
    val coming =
        appointments(items, events).map { one ->
            val sub = listOfNotNull(one.at?.let(::time), one.place).joinToString(", ")
            Row(one.title, sub.ifEmpty { null }, "appointment", one.item?.let { Page.Thing(it.id) })
        }
    val rest = pressing(items).map { rowOf(it, words) }
    val tasks = tasks(items).size
    val shopping = shopping(items).size
    return coming + rest +
        listOfNotNull(
            Row(words.app_watch_forToday, words.app_watch_tasks(tasks), "task", Page.Tasks).takeIf { tasks > 0 },
            Row(words.app_watch_shopping, shopping.toString(), "entry", Page.Shopping).takeIf { shopping > 0 },
        )
}
