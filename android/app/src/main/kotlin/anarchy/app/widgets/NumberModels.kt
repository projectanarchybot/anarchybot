// The widgets of the numbers of the person, each as its approved drawing.
package anarchy.app.widgets

import anarchy.shared.generated.Icons
import anarchy.shared.glance.Measure
import anarchy.shared.glance.Scene
import androidx.compose.runtime.Composable
import androidx.compose.ui.unit.dp
import androidx.glance.GlanceModifier
import androidx.glance.LocalContext
import androidx.glance.layout.Column
import androidx.glance.layout.Row
import androidx.glance.layout.Spacer
import androidx.glance.layout.fillMaxSize
import androidx.glance.layout.fillMaxWidth
import androidx.glance.layout.height

private const val NUMBER = 41
private const val HEAD = 44

/** What the icon and the bar take of the card of the money. */
private const val AROUND_AMOUNT = 54

/** What the label and the value of a number leave for each other. */
private const val VALUE = 0.55f

@Composable
fun Spending(
    paint: Paint,
    money: Scene.Money,
) {
    val words = listOf(money.title, money.amount, money.note).filter { it.isNotEmpty() }.joinToString(", ")
    Surface(paint, money.open, words, money.since) {
        Column(GlanceModifier.fillMaxSize()) {
            IconOf(paint, Icons.wallet, 40, "green")
            Spacer(GlanceModifier.defaultWeight())
            Say(paint, money.amount, Type.Value, inside())
            // With very large letters a second line would push the bar out of the card.
            val scale = LocalContext.current.resources.configuration.fontScale
            val taken = AROUND_AMOUNT + (Type.Value.line * scale).toInt()
            val lines = if (money.part == null || fitting(taken, (Type.Note.line * scale).toInt()) >= 2) 2 else 1
            val tone = paint.color(if (money.over) "orangeInk" else "muted")
            Say(paint, money.note, Type.Note, inside(), tone, lines = lines)
            money.part?.let {
                Gap(6)
                Bar(paint, it, if (money.over) "orange" else "green", inside())
            }
        }
    }
}

@Composable
fun Week(
    paint: Paint,
    week: Scene.Week,
) {
    val shown = week.numbers.take(fitting(HEAD, rowHeight(NUMBER)))
    val words = (listOf(week.title, week.line) + week.numbers.map { "${it.label} ${it.value}" }).joinToString(", ")
    Surface(paint, week.open, words, week.since) {
        Column(GlanceModifier.fillMaxSize()) {
            Head(paint, Icons.heartPulse, "red", 36, week.title, week.line, inside())
            Gap(8)
            Column(GlanceModifier.fillMaxWidth()) { shown.forEach { Number(paint, it) } }
        }
    }
}

@Composable
private fun Number(
    paint: Paint,
    measure: Measure,
) = Column(GlanceModifier.fillMaxWidth().height(rowHeight(NUMBER).dp)) {
    Spacer(GlanceModifier.defaultWeight())
    Row(GlanceModifier.fillMaxWidth()) {
        Column(GlanceModifier.defaultWeight()) { Say(paint, measure.label, Type.Body, inside() * (1 - VALUE)) }
        Say(paint, measure.value, Type.Strong, inside() * VALUE)
    }
    Gap(6)
    Bar(paint, measure.part, measure.color, inside())
}
