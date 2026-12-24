// What the widgets keep on the device, private to the app and out of any backup, as the cache is.
package anarchy.app.widgets

import anarchy.shared.contract.Wire
import anarchy.shared.glance.Choice
import anarchy.shared.glance.Fetched
import anarchy.shared.glance.Pending
import android.content.Context
import androidx.core.content.edit
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.asStateFlow
import kotlinx.coroutines.flow.update
import kotlinx.serialization.KSerializer
import kotlinx.serialization.builtins.ListSerializer

private const val FETCHED = "fetched"
private const val PENDING = "pending"

private fun choiceOf(appWidgetId: Int) = "choice $appWidgetId"

class Shelf(
    context: Context,
) {
    private val kept = context.getSharedPreferences("widgets", Context.MODE_PRIVATE)

    private val mutable = MutableStateFlow(0)

    /** Another number: what the widgets show may have changed. */
    val changes = mutable.asStateFlow()

    fun changed() = mutable.update { it + 1 }

    private fun <T> read(
        key: String,
        serializer: KSerializer<T>,
    ): T? = kept.getString(key, null)?.let { runCatching { Wire.decodeFromString(serializer, it) }.getOrNull() }

    private fun <T> write(
        key: String,
        serializer: KSerializer<T>,
        value: T,
    ) = kept.edit { putString(key, Wire.encodeToString(serializer, value)) }

    fun choice(appWidgetId: Int): Choice? = read(choiceOf(appWidgetId), Choice.serializer())

    fun choose(
        appWidgetId: Int,
        choice: Choice,
    ) = write(choiceOf(appWidgetId), Choice.serializer(), choice)

    fun drop(appWidgetId: Int) = kept.edit { remove(choiceOf(appWidgetId)) }

    var fetched: Fetched
        get() = read(FETCHED, Fetched.serializer()) ?: Fetched()
        set(value) = write(FETCHED, Fetched.serializer(), value)

    val pending: List<Pending> get() = read(PENDING, ListSerializer(Pending.serializer())).orEmpty()

    /** Pressed twice, it is there once. */
    @Synchronized
    fun press(one: Pending) {
        val before = pending
        if (before.none { it.server == one.server && it.person == one.person && it.act.key == one.act.key }) {
            write(PENDING, ListSerializer(Pending.serializer()), before + one)
        }
    }

    @Synchronized
    fun settle(done: List<Pending>) = write(PENDING, ListSerializer(Pending.serializer()), pending - done.toSet())

    /** Nothing of the server stays. */
    @Synchronized
    fun forget() = kept.edit { clear() }
}
