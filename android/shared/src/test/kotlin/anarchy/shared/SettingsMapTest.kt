// What the settings of the phone list, and where each thing is (web/src/settings/findable.ts).
package anarchy.shared

import anarchy.shared.things.SettingsCard
import anarchy.shared.things.SettingsReader
import anarchy.shared.things.SettingsSection
import anarchy.shared.things.findSettings
import anarchy.shared.things.hasSection
import anarchy.shared.things.sectionAsked
import anarchy.shared.things.webCards
import org.junit.Assert.assertEquals
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test

private val OWNER =
    SettingsReader(owns = true, participates = true, manages = true, advanced = true, voice = true, assistant = true, browser = true)
private val MEMBER = OWNER.copy(owns = false, manages = false)
private val VIEWER = MEMBER.copy(participates = false, assistant = false)

class SettingsMapTest {
    // Catches a section listed with nothing in it for this person, or hidden with something.
    @Test
    fun `a section is listed only with something of the person in it`() {
        val of = { reader: SettingsReader -> SettingsSection.entries.filter { hasSection(reader, it) }.map { it.key } }
        assertEquals(listOf("perfil", "aparencia", "avisos", "permissoes", "dispositivos"), of(VIEWER))
        assertEquals(SettingsSection.entries.map { it.key }, of(OWNER))
    }

    // Catches a notice of the server leading to the way in, or to another section.
    @Test
    fun `the address of a section or of a card opens its section`() {
        assertEquals(SettingsSection.AVISOS, sectionAsked("avisos", OWNER))
        assertEquals(SettingsSection.SERVIDOR, sectionAsked("programa", OWNER))
        assertEquals(SettingsSection.SERVIDOR, sectionAsked("servidores", OWNER))
        assertEquals(SettingsSection.DISPOSITIVOS, sectionAsked("servidores", MEMBER))
        assertEquals(SettingsSection.PROVEDORES, sectionAsked("modelos", OWNER))
        assertEquals(SettingsSection.PESSOAS, sectionAsked("pessoas", MEMBER))
        assertNull(sectionAsked("qualquer", OWNER))
    }

    // Catches an address of a section this person does not have opening an empty screen.
    @Test
    fun `an address of what the person may not see opens the way in`() {
        assertNull(sectionAsked("programa", MEMBER))
        assertNull(sectionAsked("provedores", MEMBER))
    }

    // Catches a search that misses accents and capitals, or leads to what this person does not have.
    @Test
    fun `the search finds by the words of the person and only what they have`() {
        val said = { card: SettingsCard -> if (card == SettingsCard.LIMITE) "Limite de gasto preço" else "" }
        assertEquals(listOf(SettingsCard.LIMITE), findSettings(OWNER, "PRECO gasto", said))
        assertTrue(findSettings(MEMBER, "preco", said).isEmpty())
        assertTrue(findSettings(OWNER, "   ", said).isEmpty())
    }

    // Catches a row that opens the web where the card has no address of its own.
    @Test
    fun `what is only on the web opens its own address or that of its section`() {
        val of = { section: SettingsSection -> webCards(OWNER, section).associate { it.key to it.address(OWNER) } }
        assertEquals("dados", of(SettingsSection.DADOS)["logins"])
        assertEquals("conectores", of(SettingsSection.PROVEDORES)["conectores"])
        assertEquals("provedores", of(SettingsSection.PROVEDORES)["aperto"])
        assertTrue(webCards(VIEWER, SettingsSection.DADOS).isEmpty())
    }

    // Catches a row of the settings of the phone that still opens the browser for what the app now does itself.
    @Test
    fun `what the app has a screen of does not open the web`() {
        val done =
            listOf("ausente", "sistema", "nome", "horario", "sozinho", "antigas", "regras", "confianca", "feitos") +
                listOf("dados", "senhas", "notas", "cofre")
        val web = SettingsCard.entries.filter { it.web }.map { it.key }
        assertEquals(emptyList<String>(), done.filter { it in web })
        // How the browser opens is not a thing of the phone.
        assertNull(SettingsCard.entries.find { it.key == "jeito" })
    }
}
