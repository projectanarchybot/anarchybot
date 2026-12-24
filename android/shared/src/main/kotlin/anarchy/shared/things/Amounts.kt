/** Amounts as a person types them, in cents (web/src/things/money.ts). */
package anarchy.shared.things

import java.math.BigDecimal
import java.text.NumberFormat
import java.util.Locale

private val CENTS_AT_THE_END = Regex("[.,](\\d{1,2})$")

/** The currency meant by an amount typed without one, by the language of the screen. */
fun homeCurrency(language: String): String = if (language.startsWith("pt")) "BRL" else "USD"

/**
 * "1.204,50", "1,204.50" and "32" alike: a separator followed by one or two digits is the one of
 * the cents, the others only group.
 */
fun centsOf(text: String): Long? {
    val digits = text.filter { it.isDigit() || it == '.' || it == ',' }
    if (digits.none(Char::isDigit)) return null
    val part = CENTS_AT_THE_END.find(digits)
    val whole = digits.dropLast(part?.value?.length ?: 0).filter(Char::isDigit)
    val cents =
        part
            ?.groupValues
            ?.get(1)
            .orEmpty()
            .padEnd(2, '0')
    return (whole.toLongOrNull() ?: 0) * 100 + cents.toLong()
}

/** The amount as it is typed in this language, without the symbol. */
fun typedAmount(
    value: Long,
    language: String,
): String {
    val format = NumberFormat.getNumberInstance(Locale.forLanguageTag(language))
    format.minimumFractionDigits = 2
    return format.format(BigDecimal.valueOf(value, 2))
}
