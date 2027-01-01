// What the kept connection costs in 30 minutes with the screen off and a server that does not answer.
package anarchy.app

import anarchy.testing.shell
import anarchy.testing.until
import android.os.SystemClock
import android.util.Log
import androidx.compose.ui.test.hasText
import androidx.test.core.app.ActivityScenario
import androidx.test.ext.junit.runners.AndroidJUnit4
import org.junit.Test
import org.junit.runner.RunWith
import java.io.File
import java.net.InetAddress
import java.net.ServerSocket
import java.util.concurrent.atomic.AtomicInteger
import kotlin.concurrent.thread

private const val WATCHED_MS = 30 * 60_000L

@RunWith(AndroidJUnit4::class)
class BatteryMeasure : Walking() {
    /** In hundredths of a second, of this process. */
    private fun spent() =
        File("/proc/self/stat").readText().substringAfterLast(") ").split(" ").let { it[11].toLong() + it[12].toLong() }

    @Test
    fun thirtyMinutes() {
        wall.open()
        ActivityScenario.launch(MainActivity::class.java).use {
            enter()
            // The screen is there and read before it is left.
            await(hasText(words.noBot_title))
            keepOpen(true)
            leaveTheScreen()
            shell("input keyevent KEYCODE_SLEEP")
            shell("dumpsys battery unplug")
            shell("dumpsys batterystats --reset")
            wall.shut()
            val tries = AtomicInteger()
            // The wall takes a moment to let go of the port.
            var bound: ServerSocket? = null
            until("the port was not freed") {
                bound = runCatching { ServerSocket(port, 50, InetAddress.getByName("127.0.0.1")) }.getOrNull()
                bound != null
            }
            val door = requireNotNull(bound)
            thread {
                while (!door.isClosed) {
                    runCatching { door.accept().close() }.onSuccess { tries.incrementAndGet() }
                }
            }
            val before = spent()
            SystemClock.sleep(WATCHED_MS)
            Log.i("BATTERY", "connection tries: ${tries.get()}")
            Log.i("BATTERY", "cpu time of the app: ${(spent() - before) * 10} ms")
            door.close()
            shell("dumpsys batterystats anarchy.app").lineSequence().forEach { Log.i("BATTERY", it) }
            shell("dumpsys battery reset")
        }
    }
}
