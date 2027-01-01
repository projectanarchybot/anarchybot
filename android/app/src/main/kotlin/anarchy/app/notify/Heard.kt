// The notices of the other apps of the phone that the person let the bot read: which apps, what waits to go
// and the sending of it. Off as it comes, and then the system does not even bind the listener. Everything here
// runs in the thread of the session.
package anarchy.app.notify

import anarchy.app.Graph
import anarchy.shared.contract.NoticeCommands
import anarchy.shared.contract.PhoneNotice
import anarchy.shared.contract.Wire
import anarchy.shared.link.LinkState
import anarchy.shared.link.UNANSWERED
import anarchy.shared.things.NoticeQueue
import anarchy.shared.things.Posted
import anarchy.shared.things.Repeats
import anarchy.shared.things.mayLeave
import android.app.Notification
import android.app.NotificationManager
import android.content.ComponentName
import android.content.Context
import android.content.Intent
import android.content.pm.PackageManager
import android.net.ConnectivityManager
import android.net.Network
import android.os.Build
import android.provider.Settings
import android.service.notification.StatusBarNotification
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import androidx.core.content.edit
import kotlinx.coroutines.CompletableDeferred
import kotlinx.coroutines.Job
import kotlinx.coroutines.delay
import kotlinx.coroutines.flow.first
import kotlinx.coroutines.launch
import kotlinx.coroutines.withTimeoutOrNull
import kotlinx.serialization.builtins.ListSerializer
import java.io.File

/** A burst is sent in one go. */
private const val GATHERED_MS = 1_000L
private const val PATIENCE_MS = 15_000L
private const val AT_ONCE = 50
private const val LONGEST_TITLE = 200
private const val LONGEST_TEXT = 500

class Heard(
    private val context: Context,
    private val graph: Graph,
) {
    private val kept = context.getSharedPreferences("heard", Context.MODE_PRIVATE)
    private val file = File(context.noBackupFilesDir, "heard.json")
    private val component = ComponentName(context, Listened::class.java)

    var on by mutableStateOf(kept.getBoolean("on", false))
        private set

    /** The packages of the apps the person picked. */
    var picked by mutableStateOf(kept.getStringSet("picked", emptySet()).orEmpty().toSet())
        private set

    /** Whether Android ever let the app read, so that a permission taken away is told as such. */
    val wasAllowed get() = kept.getBoolean("allowed", false)

    private val queue by lazy { NoticeQueue(read()) }
    private val repeats = Repeats()
    private var sending: Job? = null
    private var again: ConnectivityManager.NetworkCallback? = null

    fun allowed(): Boolean {
        val yes = context.getSystemService(NotificationManager::class.java).isNotificationListenerAccessGranted(component)
        if (yes && !wasAllowed) kept.edit { putBoolean("allowed", true) }
        return yes
    }

    /** The page of Android where the person lets the app read, or takes it back. */
    fun ask(from: Context) {
        val all = Intent(Settings.ACTION_NOTIFICATION_LISTENER_SETTINGS)
        if (Build.VERSION.SDK_INT < Build.VERSION_CODES.R) return from.startActivity(all)
        val one =
            Intent(Settings.ACTION_NOTIFICATION_LISTENER_DETAIL_SETTINGS)
                .putExtra(Settings.EXTRA_NOTIFICATION_LISTENER_COMPONENT_NAME, component.flattenToString())
        // Not every phone has the page of one app.
        runCatching { from.startActivity(one) }.onFailure { from.startActivity(all) }
    }

    fun turn(value: Boolean) {
        on = value
        kept.edit { putBoolean("on", value) }
        val state = if (value) PackageManager.COMPONENT_ENABLED_STATE_ENABLED else PackageManager.COMPONENT_ENABLED_STATE_DISABLED
        context.packageManager.setComponentEnabledSetting(component, state, PackageManager.DONT_KILL_APP)
        if (!value) {
            graph.scope.launch {
                queue.clear()
                write()
                stopWaiting()
            }
        }
    }

    fun pick(
        app: String,
        value: Boolean,
    ) {
        picked = if (value) picked + app else picked - app
        kept.edit { putStringSet("picked", picked) }
        if (!value) {
            graph.scope.launch {
                queue.drop(app)
                write()
            }
        }
    }

    /** The account left this phone: nothing of it goes to the next. */
    fun forget() {
        turn(false)
        picked = emptySet()
        kept.edit { clear() }
    }

    fun posted(posted: StatusBarNotification) {
        // The cheapest question first: most notices are of apps nobody picked.
        if (!on || posted.packageName !in picked) return
        val notice = posted.notification
        val words = notice.extras
        val title = words.getCharSequence(Notification.EXTRA_TITLE)?.toString().orEmpty()
        val text =
            (words.getCharSequence(Notification.EXTRA_BIG_TEXT) ?: words.getCharSequence(Notification.EXTRA_TEXT))
                ?.toString()
                .orEmpty()
        val seen =
            Posted(
                app = posted.packageName,
                title = title,
                text = text,
                ongoing = posted.isOngoing,
                summary = notice.flags and Notification.FLAG_GROUP_SUMMARY != 0,
                progress = words.getInt(Notification.EXTRA_PROGRESS_MAX) > 0,
                category = notice.category,
            )
        if (!mayLeave(seen, context.packageName, picked)) return
        graph.scope.launch {
            if (repeats.again(posted.key, title, text)) return@launch
            val name = nameOf(posted.packageName)
            queue.add(
                PhoneNotice(
                    // The same each time it is sent, and of no other notice.
                    key = "${posted.packageName}:${notice.`when`}:${(title to text).hashCode()}",
                    app = name,
                    title = title.take(LONGEST_TITLE),
                    text = text.take(LONGEST_TEXT),
                    at = posted.postTime,
                ),
            )
            send()
        }
    }

    /** Sends what waits, once, a moment after the last call. Without a server it stays for the next time. */
    fun send() {
        if (!on) return
        graph.scope.launch {
            if (sending?.isActive == true) return@launch
            sending =
                graph.scope.launch {
                    delay(GATHERED_MS)
                    write()
                    deliver()
                }
        }
    }

    private suspend fun deliver() {
        if (queue.waiting().isEmpty()) return stopWaiting()
        val session = graph.session ?: return
        val letGo = graph.hold()
        try {
            val online = withTimeoutOrNull(PATIENCE_MS) { session.state.first { it.link == LinkState.Online } }
            while (online != null) {
                val batch = queue.next(System.currentTimeMillis(), AT_ONCE)
                if (batch.isEmpty()) break
                val answer = CompletableDeferred<String?>()
                session.askOnce(NoticeCommands.take(batch)) { answer.complete(it.error) }
                val error = withTimeoutOrNull(PATIENCE_MS) { answer.await() ?: "" } ?: UNANSWERED
                if (error == UNANSWERED) break
                // Taken, or refused by a server that will not take it later either.
                queue.taken(batch)
                write()
            }
        } finally {
            letGo()
        }
        if (queue.waiting().isEmpty()) stopWaiting() else waitForNetwork()
    }

    /** Nothing is asked over and over: a network that shows up tries again. */
    private fun waitForNetwork() {
        if (again != null) return
        val callback =
            object : ConnectivityManager.NetworkCallback() {
                override fun onAvailable(network: Network) = send()
            }
        again = callback
        context.getSystemService(ConnectivityManager::class.java).registerDefaultNetworkCallback(callback)
    }

    private fun stopWaiting() {
        again?.let { context.getSystemService(ConnectivityManager::class.java).unregisterNetworkCallback(it) }
        again = null
    }

    private fun nameOf(app: String): String =
        runCatching {
            context.packageManager.run { getApplicationLabel(getApplicationInfo(app, 0)).toString() }
        }.getOrDefault(app)

    private fun read(): List<PhoneNotice> =
        runCatching { Wire.decodeFromString(ListSerializer(PhoneNotice.serializer()), file.readText()) }.getOrDefault(emptyList())

    private fun write() {
        val waiting = queue.waiting()
        if (waiting.isEmpty()) {
            file.delete()
        } else {
            file.writeText(Wire.encodeToString(ListSerializer(PhoneNotice.serializer()), waiting))
        }
    }
}
