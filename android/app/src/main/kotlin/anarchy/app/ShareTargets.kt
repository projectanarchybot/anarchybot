// The bots in the list of the system when something is shared: one shortcut each, told to the system
// while the app knows them, and taken away with the server, the lock or the right to send.
package anarchy.app

import anarchy.shared.generated.LightPalette
import anarchy.shared.look.facePicture
import anarchy.shared.look.named
import anarchy.shared.state.TeamState
import android.content.Context
import android.content.Intent
import androidx.compose.ui.graphics.asAndroidBitmap
import androidx.core.content.pm.ShortcutInfoCompat
import androidx.core.content.pm.ShortcutManagerCompat
import androidx.core.graphics.drawable.IconCompat

/** Of the share target in `xml/shortcuts.xml`. */
private const val CATEGORY = "anarchy.app.category.BOT"
private const val PREFIX = "bot:"

/** What a sheet of sharing shows of one app, and what stays for the three of the icon (shortcuts.xml). */
private const val MOST = 4
private const val OF_THE_ICON = 3
private const val FACE_PX = 128

/** Which bot a share was sent to, when it was sent to one. */
fun Intent.sharedWith(): String? = getStringExtra(ShortcutManagerCompat.EXTRA_SHORTCUT_ID)?.removePrefix(PREFIX)

object ShareTargets {
    /** What the system was last told, so that it is told only of a change: it limits how often. */
    private var told: List<Triple<String, String, String>>? = null

    fun follow(
        context: Context,
        state: TeamState,
    ) {
        val graph = context.graph
        if (state.watches || graph.choices.lock) return clear(context)
        // Those talked with last come first, and one hidden from the list is not offered.
        val talked =
            state.workspace
                ?.conversations
                .orEmpty()
                .sortedByDescending { it.updatedAt }
                .flatMap { it.agentIds }
        val bots =
            state.bots
                .filterNot { it.id in state.arranged.hidden }
                .sortedBy { talked.indexOf(it.id).let { at -> if (at < 0) Int.MAX_VALUE else at } }
                .take(
                    (ShortcutManagerCompat.getMaxShortcutCountPerActivity(context) - OF_THE_ICON).coerceIn(0, MOST),
                )
        val now = bots.map { Triple(it.id, it.name, "${it.shape} ${it.color}") }
        if (now == told) return
        val shortcuts =
            bots.mapIndexed { rank, bot ->
                val face = facePicture(bot.shape, LightPalette.named(bot.color), FACE_PX, "resting").asAndroidBitmap()
                ShortcutInfoCompat
                    .Builder(context, PREFIX + bot.id)
                    .setShortLabel(bot.name)
                    .setIcon(IconCompat.createWithBitmap(face))
                    .setCategories(setOf(CATEGORY))
                    .setRank(rank)
                    // Only in the list of sharing: a long press on the icon of the app stays as it was.
                    .setExcludedFromSurfaces(ShortcutInfoCompat.SURFACE_LAUNCHER)
                    .setIntent(
                        Intent(context, MainActivity::class.java)
                            .setAction(Intent.ACTION_VIEW)
                            .putExtra(EXTRA_PLACE, "#/nova/${bot.id}"),
                    ).build()
            }
        if (ShortcutManagerCompat.setDynamicShortcuts(context, shortcuts)) told = now
    }

    fun clear(context: Context) {
        if (told?.isEmpty() == true) return
        ShortcutManagerCompat.removeAllDynamicShortcuts(context)
        told = emptyList()
    }
}
