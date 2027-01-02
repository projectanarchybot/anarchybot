// Telling a bot that asked where the person is, as web/src/conversation/LocationButtons.svelte: only
// at a touch, once, and no finer than the request needs.
package anarchy.app.screens

import anarchy.app.MainActivity
import anarchy.app.ui.Button
import anarchy.app.ui.Look
import anarchy.shared.contract.Approval
import anarchy.shared.contract.Commands
import anarchy.shared.look.LocalWords
import anarchy.shared.look.pageWords
import android.Manifest
import android.annotation.SuppressLint
import android.location.LocationManager
import android.os.CancellationSignal
import androidx.activity.compose.rememberLauncherForActivityResult
import androidx.activity.result.contract.ActivityResultContracts
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.testTag
import androidx.compose.ui.unit.dp
import androidx.core.location.LocationManagerCompat
import java.math.BigDecimal
import java.math.RoundingMode

/** Places after the point of a degree that say a city, a neighbourhood and a street. */
private val PLACES = mapOf("city" to 1, "neighbourhood" to 2, "street" to 3)

@Composable
internal fun Whereabouts(
    activity: MainActivity,
    approval: Approval,
    enabled: Boolean,
    refuse: () -> Unit,
) {
    val w = LocalWords.current
    val pages = pageWords()
    var finding by remember(approval.id) { mutableStateOf(false) }
    var failed by remember(approval.id) { mutableStateOf("") }
    // Only a refused permission is undone in the settings: a place that did not come is not.
    var denied by remember(approval.id) { mutableStateOf(false) }
    val places = PLACES[approval.command] ?: PLACES.getValue("city")

    fun rounded(degrees: Double) = BigDecimal.valueOf(degrees).setScale(places, RoundingMode.HALF_UP).toDouble()

    fun blocked() {
        finding = false
        failed = w.app_whereRefused
    }

    // The permission was just given by the person; without it the system throws, which is told as refused.
    @SuppressLint("MissingPermission")
    fun find() {
        val manager = activity.getSystemService(LocationManager::class.java)
        val on = manager.getProviders(true)
        val provider = listOf("fused", LocationManager.NETWORK_PROVIDER, LocationManager.GPS_PROVIDER).find { it in on }
        if (provider == null) return blocked()
        // Typed, for the library has this call for two kinds of signal.
        val never: CancellationSignal? = null
        LocationManagerCompat.getCurrentLocation(manager, provider, never, activity.mainExecutor) { found ->
            if (found == null) {
                blocked()
            } else {
                finding = false
                val shared = Commands.shareLocation(approval.id, rounded(found.latitude), rounded(found.longitude))
                activity.change(shared, { failed = it })
            }
        }
    }

    val permission =
        rememberLauncherForActivityResult(ActivityResultContracts.RequestMultiplePermissions()) { granted ->
            denied = granted.values.none { it }
            if (denied) blocked() else find()
        }

    if (denied) Refused(failed) else Failure(failed)
    Row(Modifier.fillMaxWidth(), Arrangement.spacedBy(8.dp)) {
        Button(pages.location_no, refuse, Modifier.weight(1f).testTag("refuse"), enabled = enabled)
        Button(
            pages.location_once,
            {
                finding = true
                failed = ""
                permission.launch(
                    arrayOf(Manifest.permission.ACCESS_COARSE_LOCATION, Manifest.permission.ACCESS_FINE_LOCATION),
                )
            },
            Modifier.weight(1f).testTag("allow"),
            Look.Strong,
            enabled = enabled && !finding,
        )
    }
}
