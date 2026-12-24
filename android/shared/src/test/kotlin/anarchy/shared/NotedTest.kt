// What a quick note is kept as.
package anarchy.shared

import anarchy.shared.things.things
import anarchy.shared.things.understand
import kotlinx.serialization.json.JsonPrimitive
import kotlinx.serialization.json.jsonObject
import org.junit.Assert.assertEquals
import org.junit.Test
import java.time.LocalDate

class NotedTest {
    private val today = LocalDate.of(2026, 12, 22)

    private fun kept(said: String) = understand(said, "pt", today).things("Compras", { "Alimentação" }, spoken = true)

    @Test
    fun anExpenseSaidIsKeptWithItsMoneyAndCategory() {
        val data = kept("gastei 32 reais no almoço").single().getValue("data").jsonObject
        assertEquals(JsonPrimitive(3200), data.getValue("amount").jsonObject.getValue("cents"))
        assertEquals(JsonPrimitive("voice"), data.getValue("from"))
        assertEquals(JsonPrimitive("Alimentação"), data.getValue("category"))
    }

    @Test
    fun eachThingToBuyGoesToTheList() {
        val made = kept("comprar pão e leite")
        assertEquals(listOf("Pão", "Leite").map(::JsonPrimitive), made.map { it.getValue("title") })
        assertEquals(JsonPrimitive("Compras"), made.first().getValue("list"))
    }
}
