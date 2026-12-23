// A door between the app and the server that can be shut, to try falling and coming back.
package anarchy.app

import java.io.IOException
import java.net.InetAddress
import java.net.ServerSocket
import java.net.Socket
import kotlin.concurrent.thread

/** Listens at `port` and passes everything on to `to`, both of this device. */
class Wall(
    private val port: Int,
    private val to: Int,
) {
    private var door: ServerSocket? = null
    private val open = mutableListOf<Socket>()

    @Synchronized
    fun open() {
        if (door != null) return
        val made = ServerSocket(port, 50, InetAddress.getByName("127.0.0.1"))
        door = made
        thread {
            while (!made.isClosed) {
                val from = runCatching { made.accept() }.getOrNull() ?: break
                val on = runCatching { Socket("127.0.0.1", to) }.getOrNull()
                if (on == null) {
                    from.close()
                    continue
                }
                synchronized(this) { open += listOf(from, on) }
                pass(from, on)
                pass(on, from)
            }
        }
    }

    private fun pass(
        from: Socket,
        to: Socket,
    ) = thread {
        try {
            from.getInputStream().copyTo(to.getOutputStream())
        } catch (_: IOException) {
            // The door was shut.
        } finally {
            from.close()
            to.close()
        }
    }

    @Synchronized
    fun shut() {
        door?.close()
        door = null
        open.forEach(Socket::close)
        open.clear()
    }
}
