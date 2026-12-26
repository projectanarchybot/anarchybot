// Catches the app showing its own browser of a bot on a webview that would cover the page with the
// web's closed windows.
package anarchy.shared

import anarchy.shared.link.showsTheWeb
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Test

class WebviewTest {
    @Test
    fun onlyAWebviewWithPopoversShowsTheWeb() {
        assertFalse(showsTheWeb("113.0.5672.136"))
        assertTrue(showsTheWeb("114.0.5735.60"))
        assertTrue(showsTheWeb("140.0.7339.51"))
        // Unknown is taken as old: the browser of the phone always works.
        assertFalse(showsTheWeb(null))
        assertFalse(showsTheWeb("beta"))
    }
}
