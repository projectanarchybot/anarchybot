// The widgets of the things kept and of the days, each as its approved drawing.
package anarchy.app.widgets

import anarchy.app.R
import anarchy.shared.generated.Art
import anarchy.shared.generated.Icons
import anarchy.shared.glance.Check
import anarchy.shared.glance.Moment
import anarchy.shared.glance.Scene
import androidx.compose.runtime.Composable
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import androidx.glance.GlanceModifier
import androidx.glance.LocalContext
import androidx.glance.LocalSize
import androidx.glance.layout.Alignment
import androidx.glance.layout.Box
import androidx.glance.layout.Column
import androidx.glance.layout.Row
import androidx.glance.layout.Spacer
import androidx.glance.layout.fillMaxSize
import androidx.glance.layout.fillMaxWidth
import androidx.glance.layout.height
import androidx.glance.layout.size
import androidx.glance.layout.width
import kotlin.math.max

private const val RING = 104
private const val MOMENT = 36
private const val ROW = 44
private const val ROW_LINE = 21
private const val ROW_AIR = 12

/** From this height on, the whole day instead of what comes next. */
private const val TALL = 250

/** A line grows with the letters of the system. */
@Composable
internal fun rowHeight(least: Int): Int = max(least, (ROW_LINE * LocalContext.current.resources.configuration.fontScale).toInt() + ROW_AIR)

/** How many lines of `height` fit under what takes `taken` of the card. */
@Composable
internal fun fitting(
    taken: Int,
    height: Int,
): Int = ((LocalSize.current.height.value - PADDING * 2 - taken) / height).toInt().coerceAtLeast(0)

@Composable
private fun Rows(
    paint: Paint,
    rows: List<Check>,
) = Column(GlanceModifier.fillMaxWidth()) { rows.forEach { CheckRow(paint, it, inside()) } }

/** A drawing with two lines beside it. */
@Composable
internal fun Head(
    paint: Paint,
    art: Art,
    color: String,
    size: Int,
    title: String,
    note: String,
    room: Dp,
    tone: String = "muted",
) = Row(verticalAlignment = Alignment.CenterVertically) {
    IconOf(paint, art, size, color)
    Gap(10)
    Column {
        Say(paint, title, Type.Title, room - (size + 10).dp)
        Say(paint, note, Type.Note, room - (size + 10).dp, paint.color(tone))
    }
}

@Composable
fun Next(
    paint: Paint,
    next: Scene.Next,
) = Surface(paint, next.open, "${next.time}, ${next.title}, ${next.place}") {
    Column(GlanceModifier.fillMaxSize()) {
        IconOf(paint, next.art, 40, "red")
        Spacer(GlanceModifier.defaultWeight())
        Say(paint, next.time, Type.Note, inside(), paint.color { red })
        Say(paint, next.title, Type.Title, inside(), lines = 2)
        Say(paint, next.place, Type.Note, inside(), paint.color { muted })
    }
}

@Composable
fun Day(
    paint: Paint,
    day: Scene.Day,
) {
    if (LocalSize.current.height < TALL.dp) {
        when (val next = day.next) {
            is Scene.Next -> Next(paint, next)
            is Scene.Note -> Note(paint, next)
            else -> Unit
        }
        return
    }
    val moment = rowHeight(MOMENT)
    // The head, the button under all and the line between take their room first.
    val room =
        LocalSize.current.height.value
            .toInt() - PADDING * 2 - 60 - 52 - 9
    val moments = day.moments.take((room / moment).coerceAtLeast(0))
    val tasks = day.tasks.take(((room - moments.size * moment) / rowHeight(ROW)).coerceAtLeast(0))
    Surface(paint, day.talk.tap, "${day.title}, ${day.date}", day.since) {
        Column(GlanceModifier.fillMaxSize()) {
            Row(GlanceModifier.fillMaxWidth()) {
                Column(GlanceModifier.defaultWeight()) {
                    Say(paint, day.date, Type.Note, inside() - 60.dp, paint.color { muted })
                    Say(paint, day.title, Type.Head, inside() - 60.dp)
                }
                FaceOf(paint, day.face, 48)
            }
            Gap(8)
            if (moments.isEmpty() && tasks.isEmpty()) {
                Say(paint, paint.words.app_nothingToday, Type.Body, inside(), paint.color { muted })
            }
            Column(GlanceModifier.fillMaxWidth()) { moments.forEach { MomentRow(paint, it, moment) } }
            if (moments.isNotEmpty() && tasks.isNotEmpty()) {
                Gap(4)
                Box(GlanceModifier.fillMaxWidth().height(1.dp).shape(R.drawable.widget_fill, paint.color { line }), content = {})
                Gap(4)
            }
            Column(GlanceModifier.fillMaxWidth().defaultWeight()) { tasks.forEach { CheckRow(paint, it, inside()) } }
            Press(paint, day.talk, inside())
        }
    }
}

@Composable
private fun MomentRow(
    paint: Paint,
    moment: Moment,
    height: Int,
) = Row(
    GlanceModifier.fillMaxWidth().height(height.dp).said("${moment.time} ${moment.title}"),
    verticalAlignment = Alignment.CenterVertically,
) {
    Column(GlanceModifier.width(48.dp)) { Say(paint, moment.time, Type.Label, 48.dp) }
    IconOf(paint, moment.art, 24, moment.color)
    Gap(10)
    Say(paint, moment.title, Type.Body, inside() - 82.dp)
}

@Composable
fun Tasks(
    paint: Paint,
    tasks: Scene.Tasks,
) {
    val shown = tasks.tasks.take(fitting(28, rowHeight(ROW)))
    Surface(paint, tasks.open, "${tasks.title}, ${tasks.count}", tasks.since) {
        Column(GlanceModifier.fillMaxSize()) {
            Row(GlanceModifier.fillMaxWidth(), verticalAlignment = Alignment.CenterVertically) {
                IconOf(paint, Icons.listChecks, 20, "blue")
                Gap(8)
                Column(GlanceModifier.defaultWeight()) { Say(paint, tasks.title, Type.Strong, inside() - 90.dp) }
                Say(paint, tasks.count, Type.Note, 62.dp, paint.color { muted })
            }
            Gap(8)
            if (tasks.tasks.isEmpty()) {
                Say(paint, paint.words.app_noTasks, Type.Body, inside(), paint.color { muted }, lines = 2)
            }
            Rows(paint, shown)
        }
    }
}

@Composable
fun Habit(
    paint: Paint,
    habit: Scene.Habit,
) = Surface(paint, habit.open, "${habit.label}, ${habit.count}", habit.since, padding = 12) {
    Box(GlanceModifier.fillMaxSize(), Alignment.BottomEnd) {
        Box(GlanceModifier.fillMaxSize(), Alignment.Center) {
            Picture(ring(paint, habit.done, habit.of, RING, 10), RING)
            Column(horizontalAlignment = Alignment.CenterHorizontally) {
                Say(paint, habit.count, Type.Value, 80.dp)
                Say(paint, habit.label, Type.Small, 76.dp, paint.color { muted })
            }
        }
        habit.plus?.let {
            Disc(paint, Icons.plus, paint.color { blue }, paint.color { card }, paint.words.app_addMore, it)
        }
    }
}

@Composable
fun Medicine(
    paint: Paint,
    medicine: Scene.Medicine,
) = Surface(paint, medicine.open, "${medicine.title}, ${medicine.time}", medicine.since) {
    Column(GlanceModifier.fillMaxSize()) {
        Row {
            IconOf(paint, Icons.pill, 32, "red")
            Gap(8)
            Column {
                Say(paint, medicine.title, Type.Strong, inside() - 40.dp, lines = 2)
                Say(paint, medicine.time, Type.Note, inside() - 40.dp, paint.color { muted })
            }
        }
        Spacer(GlanceModifier.defaultWeight())
        medicine.take?.let { Press(paint, it, inside()) }
    }
}

@Composable
fun Parcel(
    paint: Paint,
    parcel: Scene.Parcel,
) = Surface(paint, parcel.open, "${parcel.headline}, ${parcel.line}", parcel.since) {
    Column(GlanceModifier.fillMaxSize()) {
        IconOf(paint, Icons.`package`, 40, "orange")
        Spacer(GlanceModifier.defaultWeight())
        Say(paint, parcel.headline, Type.Title, inside(), lines = 2)
        Say(paint, parcel.line, Type.Note, inside(), paint.color { muted }, lines = 2)
    }
}

@Composable
fun Bill(
    paint: Paint,
    bill: Scene.Bill,
) = Surface(paint, bill.open, "${bill.title}, ${bill.due}, ${bill.amount}", bill.since) {
    Column(GlanceModifier.fillMaxSize()) {
        Row(GlanceModifier.fillMaxWidth()) {
            Column(GlanceModifier.defaultWeight()) {
                Head(paint, Icons.receipt, "green", 44, bill.title, bill.due, inside() - 116.dp, "orangeInk")
            }
            Say(paint, bill.amount, Type.Value, 116.dp)
        }
        Spacer(GlanceModifier.defaultWeight())
        Presses(paint, bill.keys, inside())
    }
}

@Composable
fun Dinner(
    paint: Paint,
    dinner: Scene.Dinner,
) = Surface(paint, dinner.open, "${dinner.label}, ${dinner.title}, ${dinner.missing}", dinner.since) {
    Column(GlanceModifier.fillMaxSize()) {
        Row(verticalAlignment = Alignment.CenterVertically) {
            IconOf(paint, Icons.utensils, 44, "pink")
            Gap(10)
            Column {
                Say(paint, dinner.label, Type.Note, inside() - 54.dp, paint.color { muted })
                Say(paint, dinner.title, Type.Title, inside() - 54.dp, lines = 2)
            }
        }
        Spacer(GlanceModifier.defaultWeight())
        Row(GlanceModifier.fillMaxWidth(), verticalAlignment = Alignment.CenterVertically) {
            Column(GlanceModifier.defaultWeight()) {
                Say(paint, dinner.missing, Type.Label, inside() - 148.dp, paint.color { orangeInk }, lines = 2)
            }
            dinner.add?.let { Press(paint, it, 140.dp) }
        }
    }
}

@Composable
fun Shopping(
    paint: Paint,
    shopping: Scene.Shopping,
) {
    val shown = shopping.rows.take(fitting(44 + 8 + 44, rowHeight(ROW)))
    Surface(paint, shopping.open, "${shopping.title}, ${shopping.line}, ${shopping.count}", shopping.since) {
        Column(GlanceModifier.fillMaxSize()) {
            Row(GlanceModifier.fillMaxWidth()) {
                Column(GlanceModifier.defaultWeight()) {
                    Head(paint, Icons.shoppingBasket, "orange", 36, shopping.title, shopping.line, inside() - 60.dp)
                }
                Say(paint, shopping.count, Type.Note, 60.dp, paint.color { muted })
            }
            Gap(8)
            Column(GlanceModifier.fillMaxWidth().defaultWeight()) { shown.forEach { CheckRow(paint, it, inside()) } }
            Press(paint, shopping.more, inside())
        }
    }
}
