// The numbers of the tests of the web (web/src/things/money.test.ts).
package anarchy.shared

import anarchy.shared.things.centsOf
import anarchy.shared.things.readNumber
import anarchy.shared.things.typedNumber
import org.junit.Assert.assertEquals
import org.junit.Assert.assertNull
import org.junit.Test

class AmountsTest {
    private fun read(
        written: String,
        language: String? = null,
    ) = readNumber(written, language)?.toDouble()

    @Test
    fun `a number is read in the language of who typed it`() {
        listOf(
            Triple("1.500", 1500.0, 1.5),
            Triple("1,500", 1.5, 1500.0),
            Triple("1.500,75", 1500.75, 1500.75),
            Triple("1,500.75", 1500.75, 1500.75),
            Triple("1.5", 1.5, 1.5),
            Triple("1,5", 1.5, 1.5),
            Triple("1.234.567", 1234567.0, 1234567.0),
            Triple("0.500", 0.5, 0.5),
            Triple("1500.250", 1500.25, 1500.25),
            Triple(".5", 0.5, 0.5),
            Triple(" 1 500 ", 1500.0, 1500.0),
            Triple("-12", -12.0, -12.0),
            Triple("R$ -3,50", -3.5, -3.5),
            Triple("-US$ 3.50", -3.5, -3.5),
            Triple("12 €", 12.0, 12.0),
        ).forEach { (written, pt, en) ->
            assertEquals(written, pt, read(written, "pt-BR"))
            assertEquals(written, pt, read(written, "es"))
            assertEquals(written, en, read(written, "en"))
        }
    }

    @Test
    fun `money has no thousandths`() {
        listOf("1.500", "1,500", "R$ 1.500").forEach { assertEquals(it, 1500.0, read(it)) }
        assertEquals(120_450L, centsOf("R$ 1.204,50"))
        assertEquals(8_490L, centsOf("R$ 84,90."))
        assertNull(centsOf("nada"))
    }

    @Test
    fun `what is no number is not guessed`() {
        listOf("", "-", ".", "doze", "12 km", "1.2.3", "1.50,000", "1e3").forEach { assertNull(it, read(it, "pt-BR")) }
    }

    @Test
    fun `what is written in the field is read back`() {
        listOf("pt-BR", "en").forEach { assertEquals(it, 1.375, read(typedNumber(1.375, it), it)) }
    }
}
