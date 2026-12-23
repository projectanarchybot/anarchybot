// Certificates: those of the system, and one of a server of one's own only once the person has
// compared its print, which is then kept for that address.
package anarchy.shared.link

import okhttp3.OkHttpClient
import java.io.IOException
import java.net.InetSocketAddress
import java.security.KeyStore
import java.security.MessageDigest
import java.security.cert.CertificateException
import java.security.cert.X509Certificate
import javax.net.ssl.SSLContext
import javax.net.ssl.SSLSocket
import javax.net.ssl.TrustManagerFactory
import javax.net.ssl.X509TrustManager

private const val PROBE_MS = 10_000

fun printOf(certificate: X509Certificate): String =
    MessageDigest.getInstance("SHA-256").digest(certificate.encoded).joinToString(":") { "%02X".format(it) }

private fun systemTrust(): X509TrustManager {
    val factory = TrustManagerFactory.getInstance(TrustManagerFactory.getDefaultAlgorithm())
    factory.init(null as KeyStore?)
    return factory.trustManagers.filterIsInstance<X509TrustManager>().first()
}

/** What the system trusts, and besides it only the one certificate of this print. */
@Suppress("CustomX509TrustManager")
private class Pinned(
    private val print: String,
    private val system: X509TrustManager = systemTrust(),
) : X509TrustManager {
    override fun checkClientTrusted(
        chain: Array<out X509Certificate>,
        authType: String,
    ) = system.checkClientTrusted(chain, authType)

    override fun checkServerTrusted(
        chain: Array<out X509Certificate>,
        authType: String,
    ) {
        if (chain.isNotEmpty() && printOf(chain[0]) == print) return
        system.checkServerTrusted(chain, authType)
    }

    override fun getAcceptedIssuers(): Array<X509Certificate> = system.acceptedIssuers
}

fun OkHttpClient.Builder.trusting(print: String?): OkHttpClient.Builder {
    if (print == null) return this
    val trust = Pinned(print)
    val context = SSLContext.getInstance("TLS")
    context.init(null, arrayOf(trust), null)
    val usual = OkHttpClient().hostnameVerifier
    sslSocketFactory(context.socketFactory, trust)
    hostnameVerifier { host, session ->
        val shown = session.peerCertificates.firstOrNull() as? X509Certificate
        (shown != null && printOf(shown) == print) || usual.verify(host, session)
    }
    return this
}

/** Looks at the certificate a server shows and never trusts it: nothing is sent. */
@Suppress("CustomX509TrustManager")
private class Looking : X509TrustManager {
    var seen: X509Certificate? = null

    override fun checkClientTrusted(
        chain: Array<out X509Certificate>,
        authType: String,
    ): Unit = throw CertificateException("only looking")

    override fun checkServerTrusted(
        chain: Array<out X509Certificate>,
        authType: String,
    ) {
        seen = chain.firstOrNull()
        throw CertificateException("only looking")
    }

    override fun getAcceptedIssuers(): Array<X509Certificate> = emptyArray()
}

/** The print of what a server shows, for the person to compare. */
fun certificatePrint(address: Address.Good): String? {
    val looking = Looking()
    val context = SSLContext.getInstance("TLS")
    context.init(null, arrayOf(looking), null)
    try {
        (context.socketFactory.createSocket() as SSLSocket).use { socket ->
            socket.soTimeout = PROBE_MS
            socket.connect(InetSocketAddress(address.host, address.port), PROBE_MS)
            socket.startHandshake()
        }
    } catch (_: IOException) {
        // The handshake always fails: what is looked for was seen on the way.
    }
    return looking.seen?.let(::printOf)
}
