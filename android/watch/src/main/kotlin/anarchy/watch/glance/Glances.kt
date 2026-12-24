// What is seen without opening the app: the card of the day and the complications. They are told
// when something changes, and never ask by themselves.
package anarchy.watch.glance

import android.content.ComponentName
import android.content.Context
import androidx.core.content.edit
import androidx.wear.tiles.TileService
import androidx.wear.watchface.complications.datasource.ComplicationDataSourceUpdateRequester

private const val WAITING = "waiting"

object Glances {
    private fun kept(context: Context) = context.getSharedPreferences("glance", Context.MODE_PRIVATE)

    /** How many requests wait for the person, as last known. */
    fun waiting(context: Context): Int = kept(context).getStringSet(WAITING, null).orEmpty().size

    /** The conversations where something waits, as the server says them. */
    fun waiting(
        context: Context,
        tags: Set<String>,
    ) {
        if (kept(context).getStringSet(WAITING, null).orEmpty() == tags) return
        kept(context).edit { putStringSet(WAITING, tags) }
        complications(context, Waiting::class.java)
    }

    fun asked(
        context: Context,
        tag: String,
    ) = waiting(context, kept(context).getStringSet(WAITING, null).orEmpty() + tag)

    fun answered(
        context: Context,
        tag: String,
    ) = waiting(context, kept(context).getStringSet(WAITING, null).orEmpty() - tag)

    /** The day or who is signed in changed. */
    fun update(context: Context) {
        TileService.getUpdater(context).requestUpdate(DayTile::class.java)
        listOf(Next::class.java, Waiting::class.java, Talk::class.java).forEach { complications(context, it) }
    }

    private fun complications(
        context: Context,
        source: Class<*>,
    ) = ComplicationDataSourceUpdateRequester.create(context, ComponentName(context, source)).requestUpdateAll()
}
