// What the profile makes of the requests of each day of a year (web/src/settings/sections/year.ts).
package anarchy.shared.things

import anarchy.shared.contract.BotYear
import java.time.LocalDate
import kotlin.math.ceil
import kotlin.math.roundToInt

private const val WEEK = 7
private const val MOST_LEVEL = 3

/** The day of the week of the first of January, Sunday as 0. */
fun firstWeekday(year: Int) = LocalDate.of(year, 1, 1).dayOfWeek.value % WEEK

/** How many requests fell on each day of the week, Sunday first. */
fun byWeekday(
    year: Int,
    days: List<Int>,
): List<Int> {
    val sums = IntArray(WEEK)
    val first = firstWeekday(year)
    days.forEachIndexed { day, requests -> sums[(first + day) % WEEK] += requests }
    return sums.toList()
}

/** How much each day was used: 0 not at all, then 1 to 3 by the most used of them. */
fun levels(days: List<Int>): List<Int> {
    val most = (days.maxOrNull() ?: 0).coerceAtLeast(1)
    return days.map { ceil(it.toDouble() / most * MOST_LEVEL).toInt() }
}

/** Each bot with its share in a hundred, of what it cost or of the requests where no cost is known; the largest first. */
fun shares(bots: List<BotYear>): List<Pair<BotYear, Int>> {
    val spent = bots.sumOf { it.spentUsd }
    val asked = bots.sumOf { it.requests }.coerceAtLeast(1)
    return bots
        .map { bot -> bot to ((if (spent > 0) bot.spentUsd / spent else bot.requests.toDouble() / asked) * 100).roundToInt() }
        .sortedByDescending { it.second }
}
