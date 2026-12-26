// The way straight to a home while the phone is in its network. The bytes then stay there, and the
// certificate asked for is still that of its name, so an address of another network reaches nobody.
package anarchy.shared.link

import okhttp3.Dns
import okhttp3.OkHttpClient
import java.io.IOException
import java.net.InetAddress
import java.net.InetSocketAddress
import java.net.Socket
import java.net.SocketAddress
import java.net.URI
import javax.net.SocketFactory
import javax.net.ssl.HostnameVerifier
import javax.net.ssl.SSLSocket
import javax.net.ssl.SSLSocketFactory

private const val NEAR_MS = 1_200

/** What `host:port` says, when it is an address of a house. */
fun houseOf(written: String): InetSocketAddress? {
    val uri = runCatching { URI("//$written") }.getOrNull() ?: return null
    val host = uri.host ?: return null
    if (uri.port <= 0 || !isOfTheHouse(host)) return null
    return InetSocketAddress(host.removePrefix("[").removeSuffix("]"), uri.port)
}

/** `name` is that of the home, which its certificate has to prove at `house`. */
class Near(
    private val name: String,
    house: String?,
    private val encryption: () -> SSLSocketFactory,
    private val verifier: HostnameVerifier = OkHttpClient().hostnameVerifier,
) {
    @Volatile var house: String? = house
        set(value) {
            if (field != value) forget()
            field = value
        }

    /** What the last try found, until the network changes. */
    private var found: Result? = null

    private class Result(
        val address: InetSocketAddress?,
    )

    /** Tries the house again: the phone is somewhere else, or the way there failed. */
    @Synchronized
    fun forget() {
        found = null
    }

    /** Where to go instead of the name, or nothing when the home is not reached there. */
    @Synchronized
    fun address(): InetSocketAddress? {
        found?.let { return it.address }
        val there = house?.let(::houseOf)?.takeIf(::proves)
        found = Result(there)
        return there
    }

    private fun proves(there: InetSocketAddress): Boolean =
        try {
            Socket().use { plain ->
                plain.connect(there, NEAR_MS)
                plain.soTimeout = NEAR_MS
                // The name asked for, and checked, whatever the address is.
                (encryption().createSocket(plain, name, there.port, true) as SSLSocket).use { socket ->
                    socket.startHandshake()
                    verifier.verify(name, socket.session)
                }
            }
        } catch (_: IOException) {
            false
        }

    /** The name leads to the house while it is there, with no asking of the internet for it. */
    val dns =
        object : Dns {
            override fun lookup(hostname: String): List<InetAddress> =
                address()?.takeIf { hostname == name }?.let { listOf(it.address) } ?: Dns.SYSTEM.lookup(hostname)
        }

    /** A socket that goes to the port of the house, where the name says another one. */
    val sockets =
        object : SocketFactory() {
            override fun createSocket(): Socket =
                object : Socket() {
                    override fun connect(
                        endpoint: SocketAddress,
                        timeout: Int,
                    ) {
                        val there = address()
                        if (there == null || (endpoint as InetSocketAddress).address != there.address) {
                            super.connect(endpoint, timeout)
                            return
                        }
                        try {
                            super.connect(there, NEAR_MS)
                        } catch (error: IOException) {
                            forget()
                            throw error
                        }
                    }
                }

            // OkHttp makes its sockets unconnected, and only those.
            override fun createSocket(
                host: String,
                port: Int,
            ): Socket = SocketFactory.getDefault().createSocket(host, port)

            override fun createSocket(
                host: String,
                port: Int,
                localHost: InetAddress,
                localPort: Int,
            ): Socket = SocketFactory.getDefault().createSocket(host, port, localHost, localPort)

            override fun createSocket(
                host: InetAddress,
                port: Int,
            ): Socket = SocketFactory.getDefault().createSocket(host, port)

            override fun createSocket(
                address: InetAddress,
                port: Int,
                localAddress: InetAddress,
                localPort: Int,
            ): Socket = SocketFactory.getDefault().createSocket(address, port, localAddress, localPort)
        }
}
