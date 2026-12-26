// Certificates: those of the system, and, for whoever came into a server of their own by comparing
// its print, that one too.
package anarchy.shared.link

import okhttp3.OkHttpClient
import java.security.KeyStore
import java.security.MessageDigest
import java.security.cert.X509Certificate
import javax.net.ssl.SSLContext
import javax.net.ssl.TrustManagerFactory
import javax.net.ssl.X509TrustManager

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
