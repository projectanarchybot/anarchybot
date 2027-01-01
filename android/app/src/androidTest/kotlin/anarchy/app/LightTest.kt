// The sound as the device makes it light: an encoder that fails, or an Ogg file cut short, would
// send noise or nothing where the person spoke.
package anarchy.app

import anarchy.shared.voice.HEARD_RATE
import anarchy.shared.voice.WAV_HEADER
import anarchy.shared.voice.light
import androidx.test.ext.junit.runners.AndroidJUnit4
import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Test
import org.junit.runner.RunWith

@RunWith(AndroidJUnit4::class)
class LightTest {
    @Test
    fun fiveSecondsGoInAboutATenthOfTheirWeight() {
        // A square wave: the header of the WAV is never read, only what follows it.
        val wav = ByteArray(WAV_HEADER + HEARD_RATE * 10) { if (it / 40 % 2 == 0) 32 else -32 }

        val opus = checkNotNull(light(wav))

        assertEquals("OggS", String(opus, 0, 4))
        assertTrue("${opus.size} of ${wav.size}", opus.size < wav.size / 6)
    }
}
