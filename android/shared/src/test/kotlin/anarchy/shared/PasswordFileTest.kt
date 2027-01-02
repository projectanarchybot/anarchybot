// The file of passwords a browser exports, read on the phone: only what the person picks is sent.
package anarchy.shared

import anarchy.shared.contract.Brought
import anarchy.shared.things.isBank
import anarchy.shared.things.passwordsIn
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test

class PasswordFileTest {
    @Test
    fun readsWhatABrowserExportsWithQuotesAndOneForEachSiteAndName() {
        val file =
            "\uFEFFname,url,username,password\r\n" +
                "a,https://www.exemplo.com/entrar,marina,\"se,nha \"\"um\"\"\"\r\n" +
                "b,https://exemplo.com/outra,marina,segunda\r\n" +
                "c,https://loja.exemplo.com,bia,tres\n"
        assertEquals(
            listOf(Brought("exemplo.com", "marina", "segunda"), Brought("loja.exemplo.com", "bia", "tres")),
            passwordsIn(file),
        )
    }

    @Test
    fun leavesOutWhereAPasswordWouldTravelUnprotectedOrThereIsNone() {
        val file =
            "url,username,password\n" +
                "http://exemplo.com,a,um\n" +
                "http://localhost:8080/x,b,dois\n" +
                "android://app,c,tres\n" +
                "https://exemplo.com,d,\n"
        assertEquals(listOf(Brought("http://localhost:8080", "b", "dois")), passwordsIn(file))
    }

    @Test
    fun knowsAFileThatIsNoListOfPasswords() = assertNull(passwordsIn("nome,telefone\nBia,1"))

    @Test
    fun leavesBanksToBeChosenOneByOne() {
        assertTrue(isBank("bb.com.br"))
        assertTrue(isBank("meu.banco.exemplo.com"))
        assertFalse(isBank("exemplo.com"))
    }
}
