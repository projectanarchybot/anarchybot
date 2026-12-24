// The quick note, with the sentences of the tests of the web (web/src/things/understand.test.ts).
package anarchy.shared

import anarchy.shared.things.Understood
import anarchy.shared.things.quantityOf
import anarchy.shared.things.splitMany
import anarchy.shared.things.understand
import org.junit.Assert.assertEquals
import org.junit.Test
import java.time.LocalDate

/** A Tuesday. */
private val NOW = LocalDate.of(2026, 12, 22)

private fun day(written: String) = LocalDate.parse(written)

private fun paid(
    kind: String,
    title: String,
    cents: Long,
    day: String,
    category: String? = null,
    currency: String = "BRL",
) = Understood.Paid(kind, title, cents, currency, day(day), category)

private fun listed(
    vararg titles: String,
    list: String? = null,
) = Understood.Entries(titles.toList(), list)

private fun reminder(
    title: String,
    day: String? = null,
) = Understood.Reminder(title, day?.let(::day))

class UnderstandTest {
    @Test
    fun inPortuguese() {
        val lists = listOf("Compras", "Mala para Recife")
        val meant =
            listOf(
                "paguei 180 de combustível ontem" to
                    paid("expense", "Combustível", 18_000, "2026-12-21", "transport"),
                "gastei R$ 32,50 na padaria" to paid("expense", "Padaria", 3_250, "2026-12-22", "market"),
                "12 reais de café anteontem" to paid("expense", "Café", 1_200, "2026-12-20", "eating"),
                "comprei um presente 89,90 ontem" to paid("expense", "Presente", 8_990, "2026-12-21"),
                "gasto de 50 no uber sábado" to paid("expense", "Uber", 5_000, "2026-12-19", "transport"),
                "conta de luz 214,90 vence sexta" to paid("bill", "Conta de luz", 21_490, "2026-12-25", "home"),
                "boleto da escola 980 em 10 dias" to paid("bill", "Boleto da escola", 98_000, "2027-01-01"),
                "comprar café, ovos e pão" to listed("Café", "Ovos", "Pão"),
                "leite na lista de compras" to listed("Leite", list = "Compras"),
                "protetor solar pra lista mala" to listed("Protetor solar", list = "Mala para Recife"),
                "lembrar de ligar pra Helena amanhã" to reminder("Ligar pra Helena", "2026-12-23"),
                "pagar o aluguel dia 5" to reminder("Pagar o aluguel", "2027-01-05"),
                "dentista 30/12" to reminder("Dentista", "2026-12-30"),
                "ligar para o médico sexta" to reminder("Ligar para o médico", "2026-12-25"),
                "regar as plantas" to reminder("Regar as plantas"),
                // A number alone is not money.
                "o apartamento é o 42" to reminder("Apartamento é o 42"),
            )
        meant.forEach { (typed, expected) -> assertEquals(typed, expected, understand(typed, "pt", NOW, lists)) }
    }

    @Test
    fun inEnglish() {
        val meant =
            listOf(
                "paid 40 dollars for lunch yesterday" to
                    paid("expense", "Lunch", 4_000, "2026-12-21", "eating", "USD"),
                "spent $12.50 at the pharmacy" to
                    paid("expense", "Pharmacy", 1_250, "2026-12-22", "health", "USD"),
                "20 € taxi the day before yesterday" to
                    paid("expense", "Taxi", 2_000, "2026-12-20", "transport", "EUR"),
                "electricity bill 80 due friday" to
                    paid("bill", "Electricity bill", 8_000, "2026-12-25", "home", "USD"),
                "add milk and eggs to the shopping list" to listed("Milk", "Eggs", list = "Shopping"),
                "buy bread" to listed("Bread"),
                "remind me to call Helena tomorrow" to reminder("Call Helena", "2026-12-23"),
                "water the plants" to reminder("Water the plants"),
            )
        meant.forEach { (typed, expected) -> assertEquals(typed, expected, understand(typed, "en", NOW, listOf("Shopping"))) }
    }

    @Test
    fun manyThingsAtOnce() {
        assertEquals(
            listOf("Café" to "2 pacotes", "Ovos" to null, "Pão" to null),
            splitMany("2 pacotes de café, ovos e pão", "pt").map(::quantityOf),
        )
        assertEquals(emptyList<String>(), splitMany("  ", "en"))
    }
}
