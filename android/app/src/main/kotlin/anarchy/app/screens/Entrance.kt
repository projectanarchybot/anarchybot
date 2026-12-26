// Coming in, which is through the account. Its screens stay out of pictures and of the list of apps.
package anarchy.app.screens

import anarchy.app.MainActivity
import anarchy.app.graph
import androidx.compose.runtime.Composable
import androidx.compose.runtime.DisposableEffect

@Composable
fun Entrance(
    activity: MainActivity,
    expired: Boolean,
) {
    DisposableEffect(Unit) {
        activity.secret(true)
        onDispose { activity.secret(false) }
    }
    // There is a way in only where the service has a domain.
    activity.graph.signingIn?.let { AccountEntrance(activity, it, expired) }
}
