// "Anotar": what is said becomes a task of the day, a reminder, an expense, a bill or entries of a
// list, by the same rules of the web, and is shown before it is kept.
package anarchy.watch.screens

import anarchy.shared.generated.Icons
import anarchy.shared.generated.Words
import anarchy.shared.look.Icon
import anarchy.shared.look.LocalWords
import anarchy.shared.things.Understood
import anarchy.shared.things.shoppingList
import anarchy.shared.things.things
import anarchy.shared.things.understand
import anarchy.watch.data.dayName
import anarchy.watch.data.money
import anarchy.watch.ui.Both
import anarchy.watch.ui.Colors
import anarchy.watch.ui.Pill
import anarchy.watch.ui.Say
import anarchy.watch.ui.Screen
import anarchy.watch.ui.Small
import anarchy.watch.ui.Strong
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.unit.dp
import java.time.LocalDate

/** A note as understood: what was said, what it becomes, and the list it goes to. */
private class Noted(
    val said: String,
    val read: Understood,
    val list: String,
)

@Composable
fun Here.Note() {
    val w = LocalWords.current
    var noted by remember { mutableStateOf<Noted?>(null) }

    fun take(said: String) {
        val entries = graph.day.items.filter { it.kind == "entry" }
        val read = understand(said, w.language, LocalDate.now(), entries.map { it.list }.distinct())
        val named = (read as? Understood.Entries)?.list
        noted = Noted(said, read, named ?: shoppingList(entries, w))
    }

    val held = noted
    if (held == null) {
        Hearing(w.things_note, { Icon(Icons.notebookPen, Colors.yellow, size = 46.dp, lit = true) }, ::take)
        return
    }
    val write = typing(w.things_note, ::take)
    Screen(gap = 9.dp) {
        Shown(held, w)
        Both {
            Pill(w.app_watch_change, onClick = write)
            Pill(w.app_watch_right, strong = true) {
                keep(held.read.things(held.list, { w.things_categories[it] }, spoken = true))
                pages.back()
            }
        }
    }
}

@Composable
private fun Shown(
    noted: Noted,
    w: Words,
) {
    val read = noted.read
    if (read is Understood.Paid) {
        Icon(Icons.receipt, Colors.green, size = 44.dp, lit = true)
        Strong(money(read.cents, read.currency), 30f, 38f)
        val category = read.category?.let { w.things_categories[it] }
        Small(category?.let { w.app_watch_inCategory(read.title, it) } ?: read.title)
        return
    }
    Icon(Icons.notebookPen, Colors.yellow, size = 46.dp, lit = true)
    Say("“${noted.said}”", 16f, 22f)
    Small(
        when (read) {
            is Understood.Entries ->
                if (noted.list.lowercase() in w.things_shopping) {
                    w.app_watch_goesToShopping
                } else {
                    w.app_watch_goesToList(noted.list)
                }
            else ->
                listOfNotNull(
                    w.app_watch_becomesReminder,
                    (read as? Understood.Reminder)?.day?.let { dayName(it.toString()) },
                ).joinToString(", ")
        },
    )
}
