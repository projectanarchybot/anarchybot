// A door between an app and the server that can be shut, to try falling and coming back.
package anarchy.testing

import java.io.IOException
import java.net.InetAddress
import java.net.ServerSocket
import java.net.Socket
import java.util.concurrent.atomic.AtomicLong
import kotlin.concurrent.thread

/** Listens at `port` and passes everything on to `to`, both of this device. */
class Wall(
    private val port: Int,
    private val to: Int,
) {
    /** How many bytes went through, either way. */
    val passed = AtomicLong()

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
            val said = from.getInputStream()
            val heard = to.getOutputStream()
            val piece = ByteArray(DEFAULT_BUFFER_SIZE)
            while (true) {
                val length = said.read(piece)
                if (length < 0) break
                heard.write(piece, 0, length)
                passed.addAndGet(length.toLong())
            }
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
