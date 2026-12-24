// The link kept open while the app is not seen, only when the person asks for it: for a phone with
// nothing that delivers notices. The system shows that it runs.
package anarchy.app.notify

import anarchy.app.graph
import anarchy.shared.state.TeamState
import anarchy.shared.state.finished
import android.app.Notification
import android.app.Service
import android.content.Context
import android.content.Intent
import android.content.pm.ServiceInfo
import android.os.Build
import android.os.IBinder
import kotlinx.coroutines.Job
import kotlinx.coroutines.launch
import anarchy.shared.R as Shared

private const val ID = 1

class Alive : Service() {
    private var letGo: (() -> Unit)? = null
    private var watching: Job? = null

    override fun onBind(intent: Intent?): IBinder? = null

    override fun onStartCommand(
        intent: Intent?,
        flags: Int,
        startId: Int,
    ): Int {
        val graph = graph
        val words = graph.words()
        val notice =
            Notification
                .Builder(this, OPEN_CHANNEL)
                .setSmallIcon(Shared.drawable.notice_mark)
                .setContentTitle(words.app_openNotice)
                .setContentText(words.app_noticesKeepNote)
                .setContentIntent(Notices.open(this, "#/"))
                .setOngoing(true)
                .build()
        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.UPSIDE_DOWN_CAKE) {
            startForeground(ID, notice, ServiceInfo.FOREGROUND_SERVICE_TYPE_SPECIAL_USE)
        } else {
            startForeground(ID, notice)
        }
        val session = graph.session
        if (session == null || !graph.choices.keepOpen) {
            stopSelf()
            return START_NOT_STICKY
        }
        if (letGo == null) {
            letGo = graph.hold()
            watching =
                graph.scope.launch {
                    var before: TeamState? = null
                    session.state.collect { now ->
                        before?.let { tell(it, now) }
                        before = now
                    }
                }
        }
        return START_STICKY
    }

    /** A request that was not there, and a bot that was at work and is not. */
    private fun tell(
        before: TeamState,
        now: TeamState,
    ) {
        val old = before.workspace ?: return
        val new = now.workspace ?: return
        android.util.Log.w(
            "probe",
            "tell same=${old === new} visible=${graph.visible} done=${finished(old, new)} " +
                "live=${old.live.map { it.activity.state }}>${new.live.map { it.activity.state }} " +
                "freed=${old.agents.map { it.freeSince }}>${new.agents.map { it.freeSince }} " +
                "updated=${old.conversations.map { it.updatedAt }}>${new.conversations.map { it.updatedAt }} " +
                "asked=${new.requests.size}",
        )
        if (old === new || graph.visible) return
        val words = graph.words()
        // One that keeps nothing is not listed, and is told of nowhere.
        val listed = new.conversations.map { it.id }.toSet()
        val asked = old.requests.map { it.approval.id }.toSet()
        new.requests.filter { it.approval.id !in asked && it.conversationId in listed }.forEach {
            Notices.show(this, words, noticeOf(it, now.agent(it.agentId).name, words))
        }
        val stillAsked = new.requests.map { it.conversationId }.toSet()
        old.requests.filter { it.conversationId !in stillAsked }.forEach { Notices.answered(this, it.conversationId) }
        finished(old, new)
            .filter { it.conversationId !in stillAsked && it.conversationId in listed }
            .forEach {
                Notices.show(
                    this,
                    words,
                    Notice(
                        it.conversationId,
                        now.agent(it.agentId).name,
                        words.botState["done"].orEmpty(),
                        "#/conversa/${it.conversationId}",
                    ),
                )
            }
    }

    override fun onDestroy() {
        watching?.cancel()
        letGo?.invoke()
        letGo = null
        super.onDestroy()
    }

    companion object {
        fun start(context: Context) {
            context.startForegroundService(Intent(context, Alive::class.java))
        }

        fun stop(context: Context) {
            context.stopService(Intent(context, Alive::class.java))
        }
    }
}
