// What the page of health counts from the things: the doses of today and a measure over a week
// (web/src/things/health.ts).
package anarchy.shared.things

import anarchy.shared.contract.Item
import kotlinx.serialization.json.JsonPrimitive
import kotlinx.serialization.json.doubleOrNull
import java.time.LocalDate

private const val DAYS = 7L

/** The number a reading measured. */
val Item.value: Double?
    get() = (data["value"] as? JsonPrimitive)?.takeIf { !it.isString }?.doubleOrNull

/** A value as it is written: 72, 71.5. */
fun written(value: Double): String = value.toBigDecimal().stripTrailingZeros().toPlainString()

/** Whether today is still within the days a medicine is taken. */
fun Item.takenOn(today: LocalDate): Boolean = dateOrNull(field("until").ifEmpty { null })?.isBefore(today) != true

data class Day(
    val day: LocalDate,
    val reading: Item?,
)

data class Week(
    /** What is measured. */
    val measure: String,
    val days: List<Day>,
    val lowest: Double,
    val highest: Double,
    val last: Item,
) {
    /** How high a day is drawn, from 0 for the lowest of the week to 1 for the highest. */
    fun heightOf(reading: Item): Float {
        val span = (highest - lowest).takeIf { it != 0.0 } ?: 1.0
        return (((reading.value ?: lowest) - lowest) / span).toFloat()
    }
}

/** The readings of one measure over the last seven days, the latest of each day; none without one. */
fun weekOf(
    health: List<Item>,
    today: LocalDate,
): Week? {
    val measured =
        health
            .filter { it.value != null && it.field("measure").isNotEmpty() && dateOrNull(it.day) != null }
            .sortedWith(compareBy<Item> { it.day }.thenBy { it.createdAt })
    val last = measured.lastOrNull() ?: return null
    val measure = last.field("measure")
    val days =
        (DAYS - 1 downTo 0).map { back ->
            val day = today.minusDays(back)
            Day(day, measured.lastOrNull { it.day == day.toString() && it.field("measure") == measure })
        }
    val values = days.mapNotNull { it.reading?.value }
    if (values.isEmpty()) return null
    return Week(measure, days, values.min(), values.max(), last)
}
