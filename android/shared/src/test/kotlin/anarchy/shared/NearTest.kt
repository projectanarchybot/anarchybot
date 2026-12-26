// The way at home, against a certificate made here: only who proves the name asked for is gone to.
package anarchy.shared

import anarchy.shared.link.Near
import anarchy.shared.link.houseOf
import org.junit.Assert.assertEquals
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test
import java.io.File
import java.io.IOException
import java.net.InetAddress
import java.security.KeyStore
import javax.net.ssl.KeyManagerFactory
import javax.net.ssl.SSLContext
import javax.net.ssl.SSLServerSocket
import javax.net.ssl.SSLSocket
import javax.net.ssl.SSLSocketFactory
import javax.net.ssl.TrustManagerFactory
import kotlin.concurrent.thread

private const val NAME = "casa.exemplo.test"
private val PASSWORD = "rehearsal".toCharArray()

class NearTest {
    private fun certificate(): KeyStore {
        val file = File.createTempFile("casa", ".p12").apply { delete() }
        val keytool = File(System.getProperty("java.home"), "bin/keytool").path
        val made =
            ProcessBuilder(
                keytool,
                "-genkeypair",
                "-keystore",
                file.path,
                "-storetype",
                "PKCS12",
                "-storepass",
                String(PASSWORD),
                "-alias",
                "casa",
                "-keyalg",
                "EC",
                "-dname",
                "CN=$NAME",
                "-ext",
                "SAN=dns:$NAME",
                "-validity",
                "2",
            ).inheritIO().start()
        assertEquals(0, made.waitFor())
        return KeyStore.getInstance("PKCS12").apply { file.inputStream().use { load(it, PASSWORD) } }
    }

    private fun tls(store: KeyStore): SSLContext {
        val keys = KeyManagerFactory.getInstance(KeyManagerFactory.getDefaultAlgorithm()).apply { init(store, PASSWORD) }
        val trust = TrustManagerFactory.getInstance(TrustManagerFactory.getDefaultAlgorithm()).apply { init(store) }
        return SSLContext.getInstance("TLS").apply { init(keys.keyManagers, trust.trustManagers, null) }
    }

    @Test
    fun theHouseIsGoneToOnlyWhenItProvesTheName() {
        val context = tls(certificate())
        val door = context.serverSocketFactory.createServerSocket(0, 50, InetAddress.getByName("127.0.0.1")) as SSLServerSocket
        thread {
            while (!door.isClosed) {
                val from = runCatching { door.accept() as SSLSocket }.getOrNull() ?: break
                thread {
                    try {
                        from.use { it.startHandshake() }
                    } catch (_: IOException) {
                        // Who did not trust it gave up.
                    }
                }
            }
        }
        door.use {
            val house = "127.0.0.1:${door.localPort}"
            val there = Near(NAME, house, { context.socketFactory }).address()
            assertEquals(door.localPort, there?.port)
            assertNull(Near("outra.exemplo.test", house, { context.socketFactory }).address())
            // The system does not know this certificate.
            assertNull(Near(NAME, house, { SSLSocketFactory.getDefault() as SSLSocketFactory }).address())
        }
    }

    @Test
    fun onlyAnAddressOfTheHouseIsTried() {
        assertTrue(houseOf("192.168.0.2:443") != null)
        assertNull(houseOf("8.8.8.8:443"))
        assertNull(houseOf("exemplo.com:443"))
        assertNull(houseOf("192.168.0.2"))
    }
}
