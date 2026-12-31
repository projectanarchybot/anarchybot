/** Numbers as a person types them, and amounts in cents (web/src/things/money.ts). */
package anarchy.shared.things

import java.math.BigDecimal
import java.math.RoundingMode
import java.text.NumberFormat
import java.util.Locale

/** The currency meant by an amount typed without one, by the language of the screen. */
fun homeCurrency(language: String): String = if (language.startsWith("pt")) "BRL" else "USD"

private val SYMBOL = Regex("^(?:R\\$|US\\$|\\$|€|£)|(?:R\\$|US\\$|\\$|€|£)$")
private val MINUS = Regex("^[-−]")
private val MARK = Regex("[.,]")
private val DIGITS = Regex("^[.,]*\\d[\\d.,]*$")
private val UP_TO_THREE = Regex("^[1-9]\\d{0,2}$")

/**
 * With both marks, the last one holds the decimals and the other groups the thousands; a mark
 * written twice groups. A lone mark before exactly three digits cannot be told apart: in money,
 * read without a language, it groups, for no money is written with thousandths, and in any other
 * number it is what the mark is in the language the person reads in.
 */
fun readNumber(
    text: String,
    language: String? = null,
): BigDecimal? {
    var digits = text.filterNot { it.isWhitespace() || Character.isSpaceChar(it) }
    var negative = false

    fun signed() {
        if (negative || !MINUS.containsMatchIn(digits)) return
        negative = true
        digits = digits.drop(1)
    }
    signed()
    digits = digits.replaceFirst(SYMBOL, "")
    signed()
    if (!DIGITS.matches(digits)) return null
    val at = digits.lastIndexOfAny(charArrayOf('.', ','))
    var whole = digits
    var part = ""
    if (at >= 0) {
        val mark = digits[at]
        val before = digits.substring(0, at)
        val thousands = if (language?.startsWith("en") == true) ',' else '.'
        val groups = language == null || mark == thousands
        val loneThree = groups && UP_TO_THREE.matches(before) && digits.length - at == 4
        if (!loneThree && mark !in before) {
            whole = before
            part = digits.substring(at + 1)
        }
    }
    val separator = MARK.find(whole)?.value
    if (separator != null && !Regex("^\\d{1,3}(\\$separator\\d{3})*$").matches(whole)) return null
    val number = BigDecimal("0${whole.replace(MARK, "")}.$part")
    return if (negative) number.negate() else number
}

/** The cents of an amount found among other words, whatever its sign. */
fun centsOf(text: String): Long? =
    readNumber(text.filter { it.isDigit() || it == '.' || it == ',' }.trimEnd('.', ','))
        ?.movePointRight(2)
        ?.setScale(0, RoundingMode.HALF_UP)
        ?.toLong()

/** A number that is not money as it is typed in this language, which `readNumber` reads back. */
fun typedNumber(
    value: Double,
    language: String,
): String {
    val format = NumberFormat.getNumberInstance(Locale.forLanguageTag(language))
    format.isGroupingUsed = false
    format.maximumFractionDigits = MOST_DECIMALS
    return format.format(value)
}

private const val MOST_DECIMALS = 20

/** The amount as it is typed in this language, without the symbol. */
fun typedAmount(
    value: Long,
    language: String,
): String {
    val format = NumberFormat.getNumberInstance(Locale.forLanguageTag(language))
    format.minimumFractionDigits = 2
    return format.format(BigDecimal.valueOf(value, 2))
}
