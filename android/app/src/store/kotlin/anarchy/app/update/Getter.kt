// The app that came from the store: the store updates it by itself, and the button opens Google's
// own window over the app. Nothing is downloaded or installed here.
package anarchy.app.update

import anarchy.shared.state.Session
import android.content.ActivityNotFoundException
import android.content.Context
import android.content.Intent
import androidx.activity.ComponentActivity
import androidx.core.net.toUri
import com.google.android.play.core.appupdate.AppUpdateInfo
import com.google.android.play.core.appupdate.AppUpdateManagerFactory
import com.google.android.play.core.appupdate.AppUpdateOptions
import com.google.android.play.core.install.model.AppUpdateType
import com.google.android.play.core.install.model.UpdateAvailability
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.suspendCancellableCoroutine
import kotlin.coroutines.resume

internal class Getter(
    private val context: Context,
    private val updating: Updating,
    @Suppress("UNUSED_PARAMETER") scope: CoroutineScope,
) : Getting {
    private val store = AppUpdateManagerFactory.create(context)
    private var found: AppUpdateInfo? = null

    /** Whether the store has a newer one for this device, whatever the server keeps. */
    override suspend fun ready(offer: Offer?): Boolean {
        found = asked()?.takeIf { it.updateAvailability() == UpdateAvailability.UPDATE_AVAILABLE }
        return found?.isUpdateTypeAllowed(AppUpdateType.IMMEDIATE) == true
    }

    private suspend fun asked(): AppUpdateInfo? =
        suspendCancellableCoroutine { answer ->
            store.appUpdateInfo
                .addOnSuccessListener { answer.resume(it) }
                .addOnFailureListener { answer.resume(null) }
        }

    override fun get(
        activity: ComponentActivity,
        session: Session,
        offer: Offer?,
        agreed: Boolean,
    ) {
        val info = found
        if (info != null) {
            open(activity, info)
            return
        }
        // Where the window cannot be had, the page of the app in the store.
        try {
            activity.startActivity(Intent(Intent.ACTION_VIEW, "market://details?id=${context.packageName}".toUri()))
        } catch (_: ActivityNotFoundException) {
            updating.stage = Stage.Failed(Trouble.NoOffer)
        }
    }

    private fun open(
        activity: ComponentActivity,
        info: AppUpdateInfo,
    ) {
        store.startUpdateFlow(info, activity, AppUpdateOptions.newBuilder(AppUpdateType.IMMEDIATE).build())
    }

    override fun stop() = Unit

    /** An update begun in Google's window and left halfway is taken up again. */
    override fun resumed(activity: ComponentActivity) {
        store.appUpdateInfo.addOnSuccessListener {
            if (it.updateAvailability() == UpdateAvailability.DEVELOPER_TRIGGERED_UPDATE_IN_PROGRESS) open(activity, it)
        }
    }

    /** Google's window installs: nothing is asked of Android here. */
    override fun allow(activity: ComponentActivity) = Unit

    override fun outcome(status: Int): Stage = Stage.Idle
}
