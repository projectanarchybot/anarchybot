// The screen closed until the person shows who they are, by the finger, the face or the lock of the
// device. It closes the screen only: the entry in the server stays as it is.
package anarchy.app.screens

import anarchy.app.MainActivity
import anarchy.app.graph
import anarchy.app.ui.Button
import anarchy.app.ui.Look
import anarchy.app.ui.Title
import anarchy.shared.generated.LetterSizes
import anarchy.shared.look.LocalColors
import anarchy.shared.look.LocalWords
import anarchy.shared.look.Mark
import anarchy.shared.look.named
import android.app.Activity
import android.app.KeyguardManager
import android.hardware.biometrics.BiometricManager.Authenticators
import android.hardware.biometrics.BiometricPrompt
import android.os.Build
import android.os.CancellationSignal
import androidx.activity.compose.BackHandler
import androidx.activity.compose.rememberLauncherForActivityResult
import androidx.activity.result.contract.ActivityResultContracts
import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.safeDrawingPadding
import androidx.compose.runtime.Composable
import androidx.compose.runtime.DisposableEffect
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.remember
import androidx.compose.ui.Alignment
import androidx.compose.ui.ExperimentalComposeUiApi
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.testTag
import androidx.compose.ui.semantics.paneTitle
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.semantics.testTagsAsResourceId
import androidx.compose.ui.unit.dp
import androidx.compose.ui.window.Dialog
import androidx.compose.ui.window.DialogProperties

/** A window of its own over the screen, so that what was open under it, sheets too, is out of reach. */
@OptIn(ExperimentalComposeUiApi::class)
@Composable
fun Locked(activity: MainActivity) {
    val w = LocalWords.current
    val colors = LocalColors.current
    val keyguard = activity.getSystemService(KeyguardManager::class.java)
    val asking = remember { CancellationSignal() }
    // Before Android 10 the prompt of the system takes no lock of the device, so its own screen does.
    val older =
        rememberLauncherForActivityResult(ActivityResultContracts.StartActivityForResult()) {
            if (it.resultCode == Activity.RESULT_OK) activity.graph.unlock()
        }

    fun ask() {
        when {
            // With no lock on the device there is nothing to ask for.
            !keyguard.isDeviceSecure -> activity.graph.unlock()
            Build.VERSION.SDK_INT < Build.VERSION_CODES.Q -> {
                @Suppress("DEPRECATION")
                keyguard.createConfirmDeviceCredentialIntent(w.app_lockTitle, null)?.let(older::launch)
            }
            else -> {
                val prompt = BiometricPrompt.Builder(activity).setTitle(w.app_lockTitle)
                if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.R) {
                    prompt.setAllowedAuthenticators(Authenticators.BIOMETRIC_WEAK or Authenticators.DEVICE_CREDENTIAL)
                } else {
                    @Suppress("DEPRECATION")
                    prompt.setDeviceCredentialAllowed(true)
                }
                prompt.build().authenticate(
                    asking,
                    activity.mainExecutor,
                    object : BiometricPrompt.AuthenticationCallback() {
                        override fun onAuthenticationSucceeded(result: BiometricPrompt.AuthenticationResult) = activity.graph.unlock()
                    },
                )
            }
        }
    }

    // Asked once by itself; after that, only when the person presses, so that leaving stays possible.
    LaunchedEffect(Unit) { ask() }
    DisposableEffect(Unit) { onDispose { asking.cancel() } }
    Dialog(
        {},
        DialogProperties(
            dismissOnBackPress = false,
            dismissOnClickOutside = false,
            usePlatformDefaultWidth = false,
            decorFitsSystemWindows = false,
        ),
    ) {
        BackHandler { activity.moveTaskToBack(true) }
        Column(
            Modifier
                .fillMaxSize()
                .background(colors.window)
                .semantics {
                    testTagsAsResourceId = true
                    paneTitle = w.app_lockTitle
                }.safeDrawingPadding()
                .padding(32.dp),
            Arrangement.spacedBy(20.dp, Alignment.CenterVertically),
            Alignment.CenterHorizontally,
        ) {
            Mark(colors.ink, colors::named)
            Title(w.app_lockTitle, size = LetterSizes.s18)
            Button(w.app_lock, ::ask, Modifier.testTag("unlock"), Look.Strong)
        }
    }
}
