// The link kept open while the app is not seen, only when the person asks for it: for a phone with
// nothing that delivers notices. The system shows that it runs.
package anarchy.app.notify

import anarchy.app.graph
import anarchy.app.screens.COPY_ASKED_NOTICE
import anarchy.app.screens.deviceKind
import anarchy.shared.link.LinkState
import anarchy.shared.look.pageWordsOf
import anarchy.shared.state.AWAY_AFTER_MS
import anarchy.shared.state.Endings
import anarchy.shared.state.Questions
import anarchy.shared.state.TeamState
import anarchy.shared.state.whenAway
import android.app.Notification
import android.app.Service
import android.content.Context
import android.content.Intent
import android.content.pm.ServiceInfo
import android.net.ConnectivityManager
import android.os.Build
import android.os.IBinder
import kotlinx.coroutines.Job
import kotlinx.coroutines.flow.map
import kotlinx.coroutines.launch
import java.time.LocalDate
import anarchy.shared.R as Shared

private const val ID = 1

class Alive : Service() {
    private var letGo: (() -> Unit)? = null
    private var watching: Job? = null
    private var missing: Job? = null
    private val endings = Endings()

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
            // Tries again as soon as a network shows up, however long it was resting.
            letGo = graph.seen(idle = true)
            watching =
                graph.scope.launch {
                    var before: TeamState? = null
                    session.state.collect { now ->
                        before?.let { tell(it, now) }
                        remind(before, now)
                        before = now
                    }
                }
            missing =
                graph.scope.launch {
                    session.state.map { it.link == LinkState.Online }.whenAway(AWAY_AFTER_MS, ::tellAway)
                }
        }
        return START_STICKY
    }

    /** Keeps the clock of the system with the next reminder, when no notice would come by push. */
    private fun remind(
        before: TeamState?,
        now: TeamState,
    ) {
        val session = graph.session ?: return
        val things = now.workspace?.itemsRev ?: return
        if (things != before?.workspace?.itemsRev) session.read(Questions.ahead(LocalDate.now().toString()))
        if (before != null && before.read["ahead"] == now.read["ahead"] && before.writes == now.writes) return
        if (graph.choices.notices && Deliverer.name(this) != null) return
        remindNext(this, now.things("ahead"), System.currentTimeMillis())
    }

    /** Says nothing when it is the phone that has no network. */
    private fun tellAway() {
        if (getSystemService(ConnectivityManager::class.java).activeNetwork == null) return
        val words = graph.words()
        val name =
            graph.session
                ?.state
                ?.value
                ?.workspace
                ?.serverName
        Notices.show(this, words, Notice("away", name?.let(words::app_openAwayNamed) ?: words.app_openAway, ""))
    }

    /** A request that was not there, and a bot that was at work and is not. */
    private fun tell(
        before: TeamState,
        now: TeamState,
    ) {
        val old = before.workspace ?: return
        val new = now.workspace ?: return
        if (old === new) return
        val ended = endings.of(old, new)
        if (graph.visible) return
        val words = graph.words()
        // One that keeps nothing is not listed, and is told of nowhere.
        val listed = new.conversations.map { it.id }.toSet()
        val asked = old.requests.map { it.approval.id }.toSet()
        new.requests.filter { it.approval.id !in asked && it.conversationId in listed }.forEach {
            Notices.show(this, words, noticeOf(it, now.agent(it.agentId).name, words))
        }
        val waiting =
            old.anywhere
                ?.arrivals
                .orEmpty()
                .map { it.id }
                .toSet()
        new.anywhere?.arrivals.orEmpty().filter { it.id !in waiting }.takeIf { now.owns }?.forEach {
            val pages = pageWordsOf(words.language)
            Notices.show(this, words, Notice("door", pages.arrival_title, pages.deviceKind(it)))
        }
        val copy = new.anywhere?.copyAsked
        if (copy == null && old.anywhere?.copyAsked != null) {
            Notices.cancel(this, COPY_ASKED_NOTICE)
        } else if (copy != null && copy.id != old.anywhere?.copyAsked?.id && now.owns) {
            val pages = pageWordsOf(words.language)
            Notices.show(this, words, Notice(COPY_ASKED_NOTICE, pages.restore_askTitle, pages.restore_askText(copy.label)))
        }
        val stillAsked = new.requests.map { it.conversationId }.toSet()
        old.requests.filter { it.conversationId !in stillAsked }.forEach { Notices.answered(this, it.conversationId) }
        // Who was silenced says nothing of what ended; what it asks still comes, above.
        val moment = System.currentTimeMillis()
        val silent =
            now.arranged.muted
                .filter { one -> one.until?.let { it > moment } != false }
                .map { it.id }
                .toSet()
        ended
            .filter { it.conversationId !in stillAsked && it.conversationId in listed && it.agentId !in silent }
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
        missing?.cancel()
        letGo?.invoke()
        letGo = null
        remindNext(this, emptyList(), 0)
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
