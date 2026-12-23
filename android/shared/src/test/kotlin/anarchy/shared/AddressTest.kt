package anarchy.shared

import anarchy.shared.link.Address
import anarchy.shared.link.addressOf
import org.junit.Assert.assertEquals
import org.junit.Assert.assertSame
import org.junit.Test

class AddressTest {
    private fun origin(written: String) = (addressOf(written) as Address.Good).origin

    @Test
    fun theHouseMayBeSpokenToOverHttp() {
        assertEquals("http://192.168.0.7:4317", origin("192.168.0.7:4317"))
        assertEquals("http://10.1.2.3", origin("http://10.1.2.3/"))
        assertEquals("http://172.31.0.1", origin("172.31.0.1"))
        assertEquals("http://casa.local:4317", origin("casa.local:4317"))
        assertEquals("http://localhost:4317", origin("localhost:4317"))
        assertEquals("http://[fd00::1]:4317", origin("http://[fd00::1]:4317"))
    }

    @Test
    fun anythingElseOverHttpIsRefused() {
        for (written in listOf("http://exemplo.com", "http://8.8.8.8", "http://172.32.0.1", "http://casa.local.exemplo.com")) {
            assertSame(written, Address.Open, addressOf(written))
        }
    }

    @Test
    fun anyOtherNameIsTakenAsHttps() {
        assertEquals("https://casa.exemplo.ts.net", origin("casa.exemplo.ts.net"))
    }

    @Test
    fun theLinkOfAPairingKeepsItsPath() {
        assertEquals("/enter?pair=ab12", (addressOf("http://192.168.0.7:4317/enter?pair=ab12") as Address.Good).path)
    }

    @Test
    fun whatIsNotAnAddressIsSaidSo() {
        for (written in listOf("", "uma frase qualquer", "ftp://casa.local", "http://eu:senha@casa.local")) {
            assertSame(written, Address.Bad, addressOf(written))
        }
    }
}
