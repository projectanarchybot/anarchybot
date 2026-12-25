// What the watch says when it, the phone or the server is too old for the others: each with the way
// out, and never a screen with nothing to do.
package anarchy.watch.screens

import anarchy.shared.look.LocalWords
import anarchy.watch.ui.Colors
import anarchy.watch.ui.Pill
import anarchy.watch.ui.Screen
import anarchy.watch.ui.Small
import anarchy.watch.ui.Strong
import android.content.ActivityNotFoundException
import android.content.Context
import android.content.Intent
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.unit.dp
import androidx.core.net.toUri

private val WIDE = 172.dp

/** The page of this app in the store of the watch. Whether there is a store to show it. */
private fun openStore(context: Context): Boolean =
    try {
        context.startActivity(Intent(Intent.ACTION_VIEW, "market://details?id=${context.packageName}".toUri()))
        true
    } catch (_: ActivityNotFoundException) {
        false
    }

@Composable
fun WatchOld() {
    val w = LocalWords.current
    val context = LocalContext.current
    var missing by rememberSaveable { mutableStateOf(false) }
    Screen {
        Strong(w.app_watch_updateApp, 16f, 21f)
        // An app put in by hand has no page there: the sentence below says the other way.
        if (!missing) Pill(w.app_watch_openStore, strong = true, width = WIDE) { missing = !openStore(context) }
        Small(w.app_watch_sameWay)
    }
}

@Composable
fun PhoneOld() {
    val w = LocalWords.current
    OnThePhone(w.app_watch_updatePhone, w.app_watch_sameWay, "#/")
}

@Composable
fun ServerOld() {
    val w = LocalWords.current
    OnThePhone(w.app_watch_serverOld, w.app_watch_askCarer, "#/configuracoes")
}

@Composable
private fun OnThePhone(
    title: String,
    text: String,
    place: String,
) {
    val w = LocalWords.current
    val context = LocalContext.current
    var said by rememberSaveable { mutableStateOf("") }
    Screen {
        Strong(title, 16f, 21f)
        Small(text)
        Pill(w.app_watch_openOnPhone, strong = true, width = WIDE) {
            said = w.app_watch_opened
            openOnPhone(context, place) { said = w.app_watch_noPhone }
        }
        if (said.isNotEmpty()) Small(said, Colors.muted)
    }
}
