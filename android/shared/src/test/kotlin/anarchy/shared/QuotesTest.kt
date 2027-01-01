// What stands for an answer that is replied to: it must be words a person read, never the marks of
// Markdown, and no longer than the web takes (web/src/conversation/quoting.ts).
package anarchy.shared

import anarchy.shared.contract.Commands
import anarchy.shared.contract.Quote
import anarchy.shared.state.excerptOf
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Test

class QuotesTest {
    @Test
    fun theFirstSentenceStandsForTheAnswer() {
        assertEquals("Comprei o pão.", excerptOf("Comprei o pão. O leite acabou."))
    }

    @Test
    fun theMarksOfMarkdownAreNotWords() {
        assertEquals("Lista da semana", excerptOf("\n## **Lista** da `semana`\n\n- pão"))
        assertEquals("pão", excerptOf("- [ ] pão\n- leite"))
        assertEquals("a receita", excerptOf("> [a receita](https://exemplo.com)"))
        assertEquals("Item Preço", excerptOf("| Item | Preço |\n|---|---|\n| pão | 2 |"))
    }

    @Test
    fun aFenceOfCodeIsPassedOver() {
        assertEquals("ls -la", excerptOf("```sh\nls -la\n```"))
    }

    @Test
    fun aLongLineIsCutWhereTheWebCutsIt() {
        assertEquals("a".repeat(80), excerptOf("a".repeat(200)))
    }

    @Test
    fun nothingToReadIsNothing() {
        assertEquals("", excerptOf("\n---\n```\n```"))
    }

    @Test
    fun aReplyCarriesWhatItIsAboutAndAPlainMessageSaysNothingOfIt() {
        val about = listOf(Quote("m1", "o pão"))
        assertTrue(Commands.send("c1", "m2", "sim", quotes = about).frame(1).contains(""""quotes":[{"messageId":"m1","piece":"o pão"}]"""))
        assertFalse(Commands.send("c1", "m2", "sim").frame(1).contains("quotes"))
    }
}
