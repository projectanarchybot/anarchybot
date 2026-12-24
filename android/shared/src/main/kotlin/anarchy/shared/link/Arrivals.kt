// The door of the app of the phone and of that of the watch for what the other one sends.
package anarchy.shared.link

import com.google.android.gms.wearable.MessageEvent
import com.google.android.gms.wearable.WearableListenerService

/** The application of each app is one, and takes what arrives. */
interface Hears {
    fun heard(
        path: String,
        data: ByteArray,
    )
}

/** The system of the phone and of the watch binds it, and the library checks that it is who does. */
class Arrivals : WearableListenerService() {
    override fun onMessageReceived(event: MessageEvent) = (application as Hears).heard(event.path, event.data)
}
