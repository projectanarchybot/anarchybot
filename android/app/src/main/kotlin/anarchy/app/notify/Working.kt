// The work that goes on, on the lock screen: a notice of progress, which Android 16 may show as a
// live update. On a locked device only who works is said.
package anarchy.app.notify

import anarchy.app.graph
import anarchy.app.widgets.ActionReceiver
import anarchy.shared.contract.Live
import anarchy.shared.generated.LightPalette
import anarchy.shared.glance.clockOf
import anarchy.shared.link.LinkState
import anarchy.shared.look.facePicture
import anarchy.shared.look.named
import anarchy.shared.state.TeamState
import android.app.NotificationManager
import android.app.PendingIntent
import android.content.Context
import androidx.compose.ui.graphics.asAndroidBitmap
import androidx.compose.ui.graphics.toArgb
import androidx.core.app.NotificationCompat
import java.time.ZoneId
import anarchy.shared.R as Shared

const val WORKING_CHANNEL = "working"
private const val PREFIX = "work:"
private const val FACE_PX = 128

/** Past this without news it is taken away: what it says may long be over. */
private const val STALE_MS = 60 * 60 * 1000L

object Working {
    fun tag(conversationId: String) = "$PREFIX$conversationId"

    /** Shows the work of each conversation while the app is not in front, and takes away what ended. */
    fun follow(
        context: Context,
        server: String,
        state: TeamState,
    ) {
        val graph = context.graph
        val manager = context.getSystemService(NotificationManager::class.java)
        val online = state.link == LinkState.Online
        val working =
            state.workspace
                ?.live
                .orEmpty()
                .filter { it.activity.state == "working" }
                .distinctBy { it.conversationId }
        val wanted =
            if (graph.visible || !graph.choices.notices || !Notices.allowed(context)) {
                emptyList()
            } else {
                working
            }
        val shown = manager.activeNotifications.mapNotNull { it.tag }.filter { it.startsWith(PREFIX) }
        // Without news nothing is known to have ended: what shows stays, and says since when.
        if (online || graph.visible) {
            (shown - wanted.map { tag(it.conversationId) }.toSet()).forEach { manager.cancel(it, 0) }
        }
        wanted.forEach { show(context, server, state, it, online) }
    }

    fun cancel(
        context: Context,
        conversationId: String,
    ) = Notices.cancel(context, tag(conversationId))

    private fun show(
        context: Context,
        server: String,
        state: TeamState,
        live: Live,
        online: Boolean,
    ) {
        val words = context.graph.words()
        val bot = state.agent(live.activity.agentId)
        val conversation = state.workspace?.conversations?.find { it.id == live.conversationId }
        val run =
            state.workspace
                ?.runs
                ?.find { it.conversationId == live.conversationId && it.state == "running" }
        val title = conversation?.title?.takeIf { it.isNotEmpty() } ?: words.app_channelWorking
        val line =
            run?.let { "${bot.name}, ${words.app_stepOf((it.step + 1).coerceAtMost(it.steps.size), it.steps.size)}" }
                ?: bot.name
        val open = Notices.open(context, "#/conversa/${live.conversationId}")
        val stop =
            PendingIntent.getBroadcast(
                context,
                "stop ${live.conversationId}".hashCode(),
                ActionReceiver.stop(context, server, state.me, live.conversationId, live.activity.agentId),
                PendingIntent.FLAG_IMMUTABLE or PendingIntent.FLAG_UPDATE_CURRENT,
            )
        val face = facePicture(bot.shape, LightPalette.named(bot.color), FACE_PX, "working").asAndroidBitmap()

        fun builder() =
            NotificationCompat
                .Builder(context, WORKING_CHANNEL)
                .setSmallIcon(Shared.drawable.notice_mark)
                .setLargeIcon(face)
                .setColor(LightPalette.green.toArgb())
        val locked =
            builder()
                .setContentTitle(bot.name)
                .setContentText(words.botState["working"])
                .build()
        val progress =
            NotificationCompat
                .ProgressStyle()
                .also { style ->
                    if (run == null) {
                        style.setProgressIndeterminate(true)
                    } else {
                        style.addProgressSegment(NotificationCompat.ProgressStyle.Segment(run.steps.size.coerceAtLeast(1)))
                        style.setProgress(run.step)
                    }
                }
        val made =
            builder()
                .setContentTitle(title)
                .setContentText(line)
                .setStyle(progress)
                .setContentIntent(open)
                .setOngoing(true)
                .setOnlyAlertOnce(true)
                .setRequestPromotedOngoing(true)
                .setCategory(NotificationCompat.CATEGORY_PROGRESS)
                .setVisibility(NotificationCompat.VISIBILITY_PRIVATE)
                .setPublicVersion(locked)
                .setTimeoutAfter(STALE_MS)
                .addAction(
                    NotificationCompat.Action
                        .Builder(0, words.app_stopIt, stop)
                        .setAuthenticationRequired(true)
                        .build(),
                ).addAction(0, words.app_openIt, open)
        live.activity.since?.let {
            made.setWhen(it).setShowWhen(true).setUsesChronometer(online)
            if (!online) made.setSubText(words.app_oldSince(clockOf(System.currentTimeMillis(), ZoneId.systemDefault())))
        }
        context.getSystemService(NotificationManager::class.java).notify(tag(live.conversationId), 0, made.build())
    }
}
