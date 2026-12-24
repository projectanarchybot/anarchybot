// The widgets of the things kept and of the days.
package anarchy.shared.glance

import anarchy.shared.contract.Agent
import anarchy.shared.contract.Item
import anarchy.shared.generated.Art
import anarchy.shared.generated.Icons
import anarchy.shared.things.Line
import anarchy.shared.things.amount
import anarchy.shared.things.date
import anarchy.shared.things.doneOn
import anarchy.shared.things.doneThisWeek
import anarchy.shared.things.doses
import anarchy.shared.things.field
import anarchy.shared.things.lines
import anarchy.shared.things.missingFor
import anarchy.shared.things.next
import anarchy.shared.things.timesAWeek
import java.time.Instant
import java.time.LocalDate
import java.time.LocalTime
import java.time.ZoneId

private val MOMENT_LOOKS: Map<String, Pair<Art, String>> =
    mapOf(
        "event" to (Icons.calendar to "red"),
        "appointment" to (Icons.users to "pink"),
        "reminder" to (Icons.bell to "blue"),
        "bill" to (Icons.receipt to "green"),
        "parcel" to (Icons.`package` to "orange"),
    )

private fun Item.due(zone: ZoneId): String = dueAt?.let { clockOf(it, zone) }.orEmpty()

private fun check(
    input: Input,
    task: Item,
): Check {
    val done = task.doneAt != null
    val deed = if (done) Deed.Undone else Deed.Done
    // One that comes back is taken back only in the app.
    val tap =
        if (done && task.repeat != null) {
            null
        } else {
            Tap.Do(Act(deed, task.id, task.kind, task.version))
        }
    return Check(task.title, done, task.due(input.zone), tap)
}

/** The tasks of today, and the late ones, with those done today. */
private fun Input.todays(): List<Item> =
    things("task")
        .filter { task ->
            val done = task.doneAt?.let { Instant.ofEpochMilli(it).atZone(zone).toLocalDate() }
            if (done != null) done == today else task.date?.isAfter(today) == false
        }.sortedWith(compareBy<Item> { it.doneAt != null }.thenBy { it.dueAt ?: Long.MAX_VALUE }.thenBy { it.createdAt })

internal fun tasks(input: Input): Scene {
    val w = input.words
    val all = input.todays()
    return Scene.Tasks(
        w.app_forToday,
        if (all.isEmpty()) "" else w.app_ofTotal(all.count { it.doneAt != null }, all.size),
        all.take(MOST_ROWS).map { check(input, it) },
        Tap.Open(HOME),
        input.since,
    )
}

private fun Input.whenOf(line: Line): String {
    val w = words
    val time = line.time?.let(::clockOf)
    return when (line.day) {
        today -> time?.let(w::app_todayAt) ?: w.today.replaceFirstChar { it.titlecase(w.locale) }
        today.plusDays(1) -> time?.let(w::app_tomorrowAt) ?: w.tomorrow.replaceFirstChar { it.titlecase(w.locale) }
        else -> {
            val day = w.shortDay(line.day, today).replaceFirstChar { it.titlecase(w.locale) }
            time?.let { w.app_dayAt(day, it) } ?: day
        }
    }
}

internal fun day(
    input: Input,
    bot: Agent,
): Scene {
    val w = input.words
    val next =
        input.agenda.next(input.today, input.time, input.zone)?.let { line ->
            val art = MOMENT_LOOKS.getValue(line.kind)
            Scene.Next(art.first, input.whenOf(line), line.title, line.place, Tap.Open(HOME))
        } ?: Scene.Note(w.app_nothingNext, w.app_widgetAbout_day, Tap.Open(HOME), Icons.calendar, "red")
    val moments =
        input.agenda
            .lines(input.today, input.zone)
            .filter { it.day == input.today }
            .take(MOST_ROWS)
            .map { line ->
                val art = MOMENT_LOOKS.getValue(line.kind)
                Moment(line.time?.let(::clockOf).orEmpty(), art.first, art.second, line.title)
            }
    return Scene.Day(
        w.longDay(input.today),
        w.app_yourDay,
        Face(bot.shape, bot.color, input.bot(bot.id).state),
        moments,
        input.todays().take(MOST_ROWS).map { check(input, it) },
        Key(w.app_talkWith(bot.name), talkTo(bot.id), strong = true, art = Icons.mic),
        next,
        input.since,
    )
}

internal fun habit(input: Input): Scene {
    val w = input.words
    val habit =
        input.things("habit").minByOrNull { it.createdAt }
            ?: return Scene.Note(w.app_noHabit, w.app_widgetAbout_habit, Tap.Open(HOME), Icons.repeat, "red")
    val done = habit.doneThisWeek(input.today)
    val plus = Tap.Do(Act(Deed.Done, habit.id, habit.kind, habit.version)).takeUnless { habit.doneOn(input.today) }
    return Scene.Habit(done, habit.timesAWeek, w.app_ofTotal(done, habit.timesAWeek), habit.title, plus, Tap.Open(HOME), input.since)
}

internal fun medicine(input: Input): Scene {
    val w = input.words
    val all =
        input
            .things("medicine")
            .filter { it.doneAt == null }
            .flatMap { medicine -> medicine.doses(input.today).map { medicine to it } }
            .sortedBy { it.second.time }
    if (all.isEmpty()) return Scene.Note(w.app_noMedicine, w.app_widgetAbout_medicine, Tap.Open(HOME), Icons.pill, "red")
    val (medicine, dose) =
        all.firstOrNull { !it.second.taken }
            ?: return Scene.Note(w.app_allTaken, w.app_widgetAbout_medicine, Tap.Open(HOME), Icons.check, "green")
    val at = runCatching { LocalTime.parse(dose.time) }.getOrNull()
    val shown = at?.let(::clockOf) ?: dose.time
    return Scene.Medicine(
        medicine.title,
        if (at?.isAfter(input.time) == true) w.app_todayAt(shown) else w.app_nowAt(shown),
        Key(w.app_took, Tap.Do(Act(Deed.Done, medicine.id, medicine.kind, medicine.version, dose.time)), strong = true),
        Tap.Open(HOME),
        input.since,
    )
}

internal fun parcel(input: Input): Scene {
    val w = input.words
    val parcel =
        input
            .things("parcel")
            .filter { it.doneAt == null }
            .sortedWith(compareBy<Item> { it.date ?: LocalDate.MAX }.thenBy { it.createdAt })
            .firstOrNull { it.date?.isBefore(input.today) != true }
            ?: return Scene.Note(w.app_noParcel, w.app_widgetAbout_parcel, Tap.Open(HOME), Icons.`package`, "orange")
    val headline =
        when (val day = parcel.date) {
            null -> w.app_onTheWay
            input.today -> w.app_arrivesToday
            input.today.plusDays(1) -> w.app_arrivesTomorrow
            else -> w.app_arrivesOn(w.shortDay(day, input.today))
        }
    val line = listOf(parcel.title, parcel.field("last_state")).filter { it.isNotEmpty() }.joinToString(", ")
    return Scene.Parcel(headline, line, Tap.Open(HOME), input.since)
}

internal fun bill(
    input: Input,
    choice: Choice,
): Scene {
    val w = input.words
    val bill =
        input
            .things("bill")
            .filter { it.doneAt == null && !input.put(it) }
            .sortedWith(compareBy<Item> { it.date ?: LocalDate.MAX }.thenBy { it.createdAt })
            .firstOrNull()
            ?: return Scene.Note(w.app_noBill, w.app_widgetAbout_bill, Tap.Open(HOME), Icons.receipt, "green")
    val day = bill.date
    val due =
        when {
            day == null -> ""
            day == input.today -> w.app_dueToday
            day == input.today.plusDays(1) -> w.app_dueTomorrow
            day.isBefore(input.today) -> w.app_overdueSince(w.shortDay(day, input.today))
            else -> w.app_dueOn(w.shortDay(day, input.today))
        }
    val amount = bill.amount?.takeIf { choice.money }?.let(w::money) ?: "—"
    return Scene.Bill(
        bill.title,
        due,
        amount,
        listOf(
            Key(w.app_later, Tap.Do(Act(Deed.Later, bill.id, bill.kind, bill.version))),
            Key(w.app_paid, Tap.Do(Act(Deed.Done, bill.id, bill.kind, bill.version)), strong = true),
        ),
        Tap.Open(HOME),
        input.since,
    )
}

/** The list of shopping among the lists: one named as such, or else the one with most in it. */
private fun Input.shoppingList(): String {
    val entries = things("entry")
    val names = entries.map { it.list }.distinct()
    return names.firstOrNull { it.lowercase(words.locale) in words.things_shopping }
        ?: names.maxByOrNull { name -> entries.count { it.list == name } }
        ?: words.things_shoppingList
}

private fun Input.entries(list: String): List<Item> = things("entry").filter { it.list == list } + added(list)

internal fun menu(input: Input): Scene {
    val w = input.words
    val meals = input.things("meal").filter { it.doneAt == null }
    val dinner = meals.firstOrNull { it.date == input.today }
    val list = input.shoppingList()
    val missing = missingFor(meals, input.entries(list), input.today)
    val lines = missing.joinToString("\n")
    val add = Key(w.app_addToList, Tap.Do(Act(Deed.Add, lines, "entry", title = lines, list = list)), strong = true)
    return Scene.Dinner(
        w.app_dinner,
        dinner?.title ?: w.app_noMeal,
        if (missing.isEmpty()) "" else w.app_missing(missing.joinToString(", ").lowercase(w.locale)),
        add.takeIf { missing.isNotEmpty() },
        Tap.Open(HOME),
        input.since,
    )
}

internal fun shopping(input: Input): Scene {
    val w = input.words
    val list = input.shoppingList()
    val all = input.entries(list).sortedWith(compareBy<Item> { it.doneAt == null }.thenBy { it.createdAt })
    val rows =
        all.take(MOST_ROWS).map { entry ->
            val done = entry.doneAt != null
            val act = Act(if (done) Deed.Undone else Deed.Done, entry.id, entry.kind, entry.version)
            // One still on its way has nothing to be marked on.
            Check(entry.title, done, entry.field("quantity"), Tap.Do(act).takeUnless { entry.version == 0 })
        }
    val bot =
        input.team?.assistantId ?: input.team
            ?.bots
            ?.firstOrNull()
            ?.id
    val more = Key(w.app_addMore, bot?.let { talkTo(it, "lista") } ?: Tap.Open(NEW_BOT), art = Icons.plus)
    val line =
        when {
            all.isEmpty() -> w.app_emptyList
            all.any { it.owner == null } -> w.app_sharedList
            else -> ""
        }
    return Scene.Shopping(
        list,
        line,
        if (all.isEmpty()) "" else w.app_ofTotal(all.count { it.doneAt != null }, all.size),
        rows,
        more,
        Tap.Open(HOME),
        input.since,
    )
}
