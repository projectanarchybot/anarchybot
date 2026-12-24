// The pages opened from the apps: which one is on, and what they share.
package anarchy.app.screens

import anarchy.app.MainActivity
import anarchy.shared.state.TeamState
import androidx.compose.runtime.Composable
import androidx.compose.runtime.DisposableEffect
import androidx.compose.runtime.rememberUpdatedState

@Composable
fun PageScreen(
    activity: MainActivity,
    state: TeamState,
    way: Way,
    place: Place.Page,
) {
    when (place.app) {
        "listas" -> if (place.arg.isEmpty()) ListsScreen(activity, state, way) else ListScreen(activity, state, way, place.arg)
        else -> way.back()
    }
}

/** A screen with values, documents or health on it stays out of screenshots and of the recent apps. */
@Composable
fun Secret(activity: MainActivity) {
    val held = rememberUpdatedState(activity)
    DisposableEffect(Unit) {
        held.value.secret(true)
        onDispose { held.value.secret(false) }
    }
}

/** A new conversation with the main bot, the request written and the camera open when `start` says so. */
fun askHelper(
    state: TeamState,
    way: Way,
    start: String,
) {
    val helper = state.bots.firstOrNull()
    way.go(if (helper == null) Place.New() else Place.Chat(null, listOf(helper.id), start))
}
