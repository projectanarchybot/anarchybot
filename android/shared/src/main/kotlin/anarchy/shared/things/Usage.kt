// The money of a month and the windows of the accounts, worked out as the web does (web/src/usage,
// web/src/limits). What is absent stays unknown: never 0% nor 100%.
package anarchy.shared.things

import anarchy.shared.contract.AgentUsage
import anarchy.shared.contract.LimitWindow
import java.math.RoundingMode
import java.text.NumberFormat
import java.util.Currency
import java.util.Locale
import kotlin.math.roundToInt
import kotlin.math.roundToLong

/** An amount of dollars, without cents when it is whole. */
fun dollars(
    value: Double,
    language: String,
): String {
    val format = NumberFormat.getCurrencyInstance(Locale.forLanguageTag(language))
    format.currency = Currency.getInstance("USD")
    val whole = value % 1.0 == 0.0
    format.minimumFractionDigits = if (whole) 0 else 2
    format.maximumFractionDigits = if (whole) 0 else 2
    format.roundingMode = RoundingMode.HALF_UP
    return format.format(value)
}

/** An amount of money in the currency it was written in, as the phone writes it. */
fun amountIn(
    cents: Long,
    currency: String,
): String {
    val format = NumberFormat.getCurrencyInstance()
    // A currency nobody knows leaves the one of the device.
    Currency.getAvailableCurrencies().find { it.currencyCode == currency }?.let { format.currency = it }
    return format.format(cents / 100.0)
}

/** What the month ends at, keeping the pace of the days so far. The first ones say too little. */
fun forecast(
    spent: Double,
    today: Int,
    length: Int,
): Long? = if (today > 3) (spent / today * length).roundToLong() else null

/** The lines of who spent, with the ones no longer there added into one, under an empty id. */
fun spentBy(
    usage: List<AgentUsage>,
    gone: (String) -> Boolean,
): List<AgentUsage> {
    val (deleted, present) = usage.partition { gone(it.agentId) }
    if (deleted.isEmpty()) return present
    // Their limits no longer hold anyone.
    return present +
        AgentUsage(
            agentId = "",
            turns = deleted.sumOf { it.turns },
            spentUsd = deleted.sumOf { it.spentUsd },
            estimated = deleted.any { it.estimated },
            unpriced = deleted.any { it.unpriced },
        )
}

/** The whole percent still to use. */
fun leftOf(window: LimitWindow): Int? = window.usedPercent?.let { (100 - it).roundToInt().coerceAtLeast(0) }

/** `red` with nothing left, `orange` when it would run out before it renews, `green` otherwise. */
fun toneOf(window: LimitWindow): String =
    when {
        leftOf(window) == 0 -> "red"
        window.runsOutAt == null -> "green"
        else -> "orange"
    }

/** The part of the window, from 0 to 1, that is still to go before it renews. */
fun timeLeft(
    window: LimitWindow,
    now: Long,
): Float? {
    val resetsAt = window.resetsAt ?: return null
    val length = window.minutes?.takeIf { it > 0 }?.let { it * 60_000L } ?: return null
    return ((resetsAt - now).toFloat() / length).coerceIn(0f, 1f)
}
