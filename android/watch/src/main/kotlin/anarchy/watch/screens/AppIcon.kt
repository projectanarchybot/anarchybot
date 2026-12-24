// The icon of an app of the web, in its colour.
package anarchy.watch.screens

import anarchy.shared.generated.AppLooks
import anarchy.shared.look.Icon
import anarchy.shared.look.named
import anarchy.watch.ui.Colors
import androidx.compose.runtime.Composable
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp

@Composable
fun AppIcon(
    key: String,
    size: Dp = 32.dp,
) {
    AppLooks[key]?.let { Icon(it.icon, Colors.named(it.color), size = size, lit = true) }
}
