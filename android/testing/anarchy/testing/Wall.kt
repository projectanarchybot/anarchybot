// A door between an app and the server that can be shut, to try falling and coming back, and that
// can answer in the server's place what a walk imitates.
package anarchy.testing

import java.io.IOException
import java.net.InetAddress
import java.net.ServerSocket
import java.net.Socket
import java.util.concurrent.atomic.AtomicLong
import kotlin.concurrent.thread

/**
 * Listens at `port` and passes everything on to `to`, both of this device. `answers` is asked about
 * the first request of each connection, by its head and body: what it gives back is the whole answer.
 */
class Wall(
    private val port: Int,
    private val to: Int,
    private val answers: ((head: String, body: String) -> String?)? = null,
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
                if (answers == null) join(from, ByteArray(0)) else thread { sift(from, answers) }
            }
        }
    }

    /** `read` is what was already taken from `from`. */
    private fun join(
        from: Socket,
        read: ByteArray,
    ) {
        val on = runCatching { Socket("127.0.0.1", to) }.getOrNull()
        if (on == null) {
            from.close()
            return
        }
        synchronized(this) { open += listOf(from, on) }
        on.getOutputStream().write(read)
        pass(from, on)
        pass(on, from)
    }

    private fun sift(
        from: Socket,
        answers: (String, String) -> String?,
    ) {
        try {
            val said = from.getInputStream()
            val head = StringBuilder()
            while (!head.endsWith("\r\n\r\n")) {
                val byte = said.read()
                if (byte < 0) return from.close()
                head.append(byte.toChar())
            }
            val length =
                Regex("(?i)content-length: *(\\d+)")
                    .find(head)
                    ?.groupValues
                    ?.get(1)
                    ?.toInt() ?: 0
            val body = ByteArray(length)
            var got = 0
            while (got < length) {
                val more = said.read(body, got, length - got)
                if (more < 0) return from.close()
                got += more
            }
            val answer = answers(head.toString(), body.decodeToString())
            if (answer == null) {
                join(from, head.toString().toByteArray(Charsets.ISO_8859_1) + body)
            } else {
                from.getOutputStream().write(answer.encodeToByteArray())
                from.close()
            }
        } catch (_: IOException) {
            from.close()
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
