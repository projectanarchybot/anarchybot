// The marks of companies the apps take from the web. It catches a file of the web that did not reach
// them, a name of the app with no picture, and an address taken for that of another company.
package anarchy.shared

import anarchy.shared.contract.AccountLimit
import anarchy.shared.generated.BrandHosts
import anarchy.shared.generated.BrandPictures
import anarchy.shared.look.brand
import anarchy.shared.look.brandAt
import anarchy.shared.look.brandOf
import org.junit.Assert.assertEquals
import org.junit.Assert.assertNull
import org.junit.Test
import java.io.File

class BrandsTest {
    @Test
    fun everyMarkOfTheWebIsInTheApp() {
        val files = File(System.getProperty("repository"), "web/src/brands").listFiles { file -> file.extension == "webp" }
        assertEquals(requireNotNull(files).map { it.nameWithoutExtension }.toSet(), BrandPictures.keys)
    }

    @Test
    fun whatTheAppNamesHasItsMark() {
        val named = listOf("claude", "codex", "google-drive", "onedrive") + BrandHosts.values
        assertEquals(emptyList<String>(), named.filter { brandOf(it) == null })
        assertEquals("openai", brandOf("codex"))
        assertNull(brandOf("somebody"))
    }

    @Test
    fun anAddressIsTakenByWholeHostsOnly() {
        assertEquals("openrouter", brandAt("https://openrouter.ai/api/v1"))
        assertEquals("openai", brandAt("https://api.openai.com/v1"))
        assertNull(brandAt("https://openai.com.example.com/v1"))
        assertNull(brandAt("https://notopenai.com"))
        assertNull(brandAt("openai"))
    }

    @Test
    fun anAccountIsToldByItsProgramOrByWhereItsServiceAnswers() {
        assertEquals("claude", AccountLimit("1", engine = "claude").brand())
        assertEquals("openrouter", AccountLimit("2", address = "https://openrouter.ai/api/v1").brand())
        assertNull(AccountLimit("3", address = "https://models.example.com/v1").brand())
    }
}
