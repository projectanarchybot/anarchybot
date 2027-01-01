// The background of the screen of conversations: each scene in each way it is shown, the window where it is chosen and
// the photo of the person, made ready and kept on the real server.
package anarchy.app

import anarchy.app.screens.background
import anarchy.app.screens.prepared
import anarchy.shared.contract.Background
import anarchy.shared.contract.BackgroundCommands
import anarchy.shared.generated.PhotoLimits
import anarchy.shared.generated.SceneLooks
import anarchy.testing.shell
import anarchy.testing.until
import android.annotation.SuppressLint
import android.graphics.Bitmap
import android.graphics.Color
import android.media.ExifInterface
import android.net.Uri
import android.os.SystemClock
import androidx.compose.ui.test.hasContentDescription
import androidx.compose.ui.test.hasText
import androidx.test.core.app.ActivityScenario
import kotlinx.coroutines.runBlocking
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Test
import java.io.File
import kotlin.math.max

/** The scene is drawn away from the screen, which Compose does not wait for. */
private const val DRAWN_MS = 800L

class BackgroundTest : Walking("ground") {
    private val chosen get() = state?.background()

    @Test
    fun theBackgroundOfTheConversations() {
        wall.open()
        ActivityScenario.launch(MainActivity::class.java).use {
            comeInWithABot()
            goBack()
            await(tag("ask"))
            withAChannel()
            everyScene()
            withoutBackground()
            fromSettings()
            withAPhoto()
        }
    }

    private fun withAChannel() {
        val bots = listOf("Tobias" to "leaf", "Lia" to "clover").map { (name, shape) -> makeBot(name, "Viagens", shape, "blue") }
        begin(bots, "bom dia")
    }

    private fun choose(
        way: String,
        scene: String,
        plain: Boolean = false,
    ) {
        // By the theme, so that the light picture is the day and the dark one the night.
        val wanted = Background(way, scene, hour = false, daily = false, plain = plain, photo = chosen?.photo)
        elsewhere { tell(BackgroundCommands.set(wanted)) }
        until("the choice did not come: $way $scene") { chosen == wanted }
    }

    private fun drawn(name: String) {
        for (theme in listOf("light", "dark")) {
            instrumentation.runOnMainSync { graph.choices.theme(theme) }
            compose.waitForIdle()
            SystemClock.sleep(DRAWN_MS)
            keepScreen("$name-$theme")
        }
    }

    private fun conversations() {
        tap(hasText(words.apps["conversas"]!!))
        await(tag("contacts"))
    }

    private fun home() {
        tap(hasText(words.apps["inicio"]!!))
        await(tag("home"))
    }

    private fun everyScene() {
        for (scene in SceneLooks.keys) {
            for (way in listOf("top", "menu", "home")) {
                choose(way, scene)
                conversations()
                drawn("fundo-$scene-$way-conversas")
                home()
                if (way == "home") drawn("fundo-$scene-$way-inicio")
            }
        }
        choose("top", "garden")
        conversations()
        await(hasText("#"))
        everythingIsNamed()
        largeAndBack("fundo-conversas")
    }

    private fun withoutBackground() {
        choose("top", "garden", plain = true)
        drawn("fundo-liso")
        home()
    }

    private fun fromSettings() {
        choose("top", "mountains")
        tap(hasText(words.apps["apps"]!!))
        tap(hasContentDescription(words.settings))
        reach(hasContentDescription(pages.background_changeNamed))
        await(tag("saveBackground"))
        drawn("fundo-janela")
        everythingIsNamed()
        shell("settings put system font_scale 2.0")
        compose.waitForIdle()
        drawn("fundo-janela-letras-grandes")
        shell("settings put system font_scale 1.0")
        compose.waitForIdle()
        reach(hasText(pages.background_scenes["sea"]!!))
        reach(tag("saveBackground"))
        awaitGone(tag("saveBackground"))
        until("the choice was not saved") { chosen?.scene == "sea" }
        goBack()
    }

    /** A drawing made here stands for the photo, with the place a camera would write in it. */
    @SuppressLint("ExifInterface") // Only to write what must not go with the photo.
    private fun withAPhoto() {
        val file = File(context.cacheDir, "taken.jpg")
        val drawing = Bitmap.createBitmap(3000, 1000, Bitmap.Config.ARGB_8888)
        drawing.eraseColor(Color.rgb(40, 140, 90))
        file.outputStream().use { drawing.compress(Bitmap.CompressFormat.JPEG, 90, it) }
        ExifInterface(file.path).apply {
            setAttribute(ExifInterface.TAG_GPS_LATITUDE, "1/1,0/1,0/1")
            setAttribute(ExifInterface.TAG_GPS_LATITUDE_REF, "N")
            setAttribute(ExifInterface.TAG_DATETIME, "2000:01:01 00:00:00")
            setAttribute(ExifInterface.TAG_ORIENTATION, ExifInterface.ORIENTATION_ROTATE_90.toString())
            saveAttributes()
        }
        val ready = requireNotNull(prepared(context, Uri.fromFile(file)))
        file.delete()
        // Upright, and within the longest side there may be.
        assertEquals(PhotoLimits.LONGEST, max(ready.picture.width, ready.picture.height))
        assertTrue(ready.picture.height > ready.picture.width)
        assertTrue(ready.bytes.size <= PhotoLimits.MOST)
        val written = ready.bytes.toString(Charsets.ISO_8859_1)
        assertFalse(written.contains("EXIF") || written.contains("XMP "))
        val kept = runBlocking { requireNotNull(graph.session).keepBackground(ready.bytes, ready.color) }
        assertTrue("the server did not take the photo", kept)
        until("the photo did not come") { chosen?.photo != null }
        choose("top", "photo")
        conversations()
        drawn("fundo-foto-conversas")
    }
}
