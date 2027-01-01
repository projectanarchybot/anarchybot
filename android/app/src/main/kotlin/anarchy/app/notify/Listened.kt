// What the system hands over of the notices of the phone, once the person let it. The service is off until
// they turn it on (Heard), and it is the system that runs it: the app keeps nothing running for this.
package anarchy.app.notify

import anarchy.app.graph
import android.service.notification.NotificationListenerService
import android.service.notification.StatusBarNotification

class Listened : NotificationListenerService() {
    override fun onListenerConnected() = graph.heard.send()

    override fun onNotificationPosted(sbn: StatusBarNotification) = graph.heard.posted(sbn)
}
