// What leaves the phone of a notice: nothing of an app that was not picked, no code of entry, nothing repeated.
package anarchy.shared

import anarchy.shared.contract.PhoneNotice
import anarchy.shared.things.NoticeQueue
import anarchy.shared.things.Posted
import anarchy.shared.things.Repeats
import anarchy.shared.things.isCodeOfEntry
import anarchy.shared.things.mayLeave
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Test

private const val OWN = "anarchy.app"
private const val BANK = "com.example.bank"

class PhoneNoticesTest {
    private val bought = Posted(BANK, "Banco Exemplo", "Compra aprovada de R$ 1.500,00 no cartão final 1234")

    private fun notice(
        key: String,
        at: Long = 1_000,
    ) = PhoneNotice(key, "Banco Exemplo", "t", "x", at)

    @Test
    fun onlyWhatAPickedAppAnnouncesLeaves() {
        assertTrue(mayLeave(bought, OWN, setOf(BANK)))
        assertFalse(mayLeave(bought, OWN, emptySet()))
        assertFalse(mayLeave(bought.copy(app = "com.example.chat"), OWN, setOf(BANK)))
        assertFalse(mayLeave(bought.copy(app = OWN), OWN, setOf(OWN)))
    }

    @Test
    fun whatGoesOnAndSummariesAndEmptyNoticesStay() {
        val picked = setOf(BANK)
        assertFalse(mayLeave(bought.copy(ongoing = true), OWN, picked))
        assertFalse(mayLeave(bought.copy(summary = true), OWN, picked))
        assertFalse(mayLeave(bought.copy(progress = true), OWN, picked))
        assertFalse(mayLeave(bought.copy(category = "transport"), OWN, picked))
        assertFalse(mayLeave(bought.copy(title = "", text = ""), OWN, picked))
    }

    @Test
    fun aCodeOfEntryNeverLeavesEvenFromAPickedApp() {
        val codes =
            listOf(
                "Seu código é 482913",
                "Codigo de verificação: 4829",
                "Use 482 913 to sign in",
                "G-482913 is your verification code",
                "Tu clave temporal es 5521",
                "Sua senha provisória: 99118",
                "Your one-time password is 123-456",
                "PIN 1234. Não compartilhe.",
            )
        for (text in codes) {
            assertTrue(text, isCodeOfEntry("Banco Exemplo", text))
            assertFalse(text, mayLeave(bought.copy(text = text), OWN, setOf(BANK)))
        }
    }

    @Test
    fun whatOnlyHasNumbersIsNoCode() {
        val others =
            listOf(
                bought.text,
                "Você pagou R$ 4500 no Mercado Exemplo",
                "Seu pedido saiu. Código de rastreio 12345678",
                "Reunião na sala 2 às 14:00",
                "Seu código de cliente mudou",
                "Use o cupom, código EXEMPLO10",
            )
        for (text in others) assertFalse(text, isCodeOfEntry("Aviso", text))
    }

    @Test
    fun theSameNoticeSaidAgainIsSentOnce() {
        val repeats = Repeats()
        assertFalse(repeats.again("a", "Entrega", "Saiu para entrega"))
        assertTrue(repeats.again("a", "Entrega", "Saiu para entrega"))
        assertFalse(repeats.again("a", "Entrega", "Entregue"))
        assertFalse(repeats.again("b", "Entrega", "Entregue"))
    }

    @Test
    fun withoutNetworkTheyWaitWithinALimitAndAnAgeAndGoOnce() {
        val queue = NoticeQueue(limit = 3, age = 100)
        listOf("a", "b", "c", "d").forEach { queue.add(notice(it)) }
        queue.add(notice("d"))
        assertEquals(listOf("b", "c", "d"), queue.waiting().map { it.key })
        queue.add(notice("e", at = 1_200))

        val sent = queue.next(now = 1_201, most = 10)
        assertEquals(listOf("e"), sent.map { it.key })

        queue.taken(sent)
        assertEquals(emptyList<PhoneNotice>(), queue.next(now = 1_201, most = 10))
    }

    @Test
    fun aBurstOfTwoHundredIsKeptWholeAndCostsLittle() {
        val queue = NoticeQueue()
        val repeats = Repeats()
        val began = System.nanoTime()
        repeat(200) {
            val posted = bought.copy(text = "Compra aprovada de R$ $it,90 em LOJA EXEMPLO")
            if (mayLeave(posted, OWN, setOf(BANK)) && !repeats.again("$it", posted.title, posted.text)) queue.add(notice("$it"))
        }
        val took = (System.nanoTime() - began) / 1_000_000
        println("200 notices filtered and queued on the phone in $took ms")

        assertEquals(200, queue.waiting().size)
        assertTrue("$took ms", took < 2_000)
    }

    @Test
    fun unpickingAnAppDropsWhatOfItWaited() {
        val queue = NoticeQueue()
        queue.add(notice("$BANK:1"))
        queue.add(notice("com.example.shop:1"))
        queue.drop(BANK)
        assertEquals(listOf("com.example.shop:1"), queue.waiting().map { it.key })
    }
}
