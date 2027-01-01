// What the store is made of: the table and the words that came with the app, and the marks, which come from
// the server as the web has them. The marks of hundreds of services are too heavy to go inside the app.
package anarchy.app.screens

import anarchy.app.MainActivity
import anarchy.app.graph
import anarchy.shared.R
import anarchy.shared.contract.ListedService
import anarchy.shared.contract.Wire
import anarchy.shared.generated.Icons
import anarchy.shared.look.BrandMark
import anarchy.shared.look.Icon
import anarchy.shared.look.LocalColors
import anarchy.shared.look.LocalWords
import anarchy.shared.look.brandAt
import anarchy.shared.state.Session
import anarchy.shared.things.ShopSaid
import anarchy.shared.things.ShopTable
import android.graphics.BitmapFactory
import android.util.LruCache
import androidx.compose.foundation.Image
import androidx.compose.foundation.border
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.produceState
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.ImageBitmap
import androidx.compose.ui.graphics.asImageBitmap
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.sync.Mutex
import kotlinx.coroutines.sync.withLock
import kotlinx.coroutines.withContext
import kotlinx.serialization.builtins.MapSerializer
import kotlinx.serialization.builtins.serializer
import java.io.File
import java.io.IOException

class ShopData(
    val table: ShopTable,
    val said: ShopSaid,
)

/** The language the store speaks in: the app is written in two. */
@Composable
fun tongue() = if (LocalWords.current.language.startsWith("pt")) "pt" else "en"

private val read = HashMap<String, ShopData>()

/** Read once for each language, off the screen's thread. Null only until then. */
@Composable
fun shopData(tongue: String): ShopData? {
    val context = LocalContext.current.applicationContext
    val data by produceState(read[tongue], tongue) {
        value =
            withContext(Dispatchers.IO) {
                fun text(id: Int) = context.resources.openRawResource(id).use { it.readBytes().decodeToString() }
                val table = Wire.decodeFromString(ShopTable.serializer(), text(R.raw.store_table))
                val said = Wire.decodeFromString(ShopSaid.serializer(), text(if (tongue == "pt") R.raw.store_pt else R.raw.store_en))
                ShopData(table, said)
            }
        value?.let { read[tongue] = it }
    }
    return data
}

private const val MARKS_HELD = 96
private const val ROUNDED_PERCENT = 24
private val ASSET = Regex("/assets/[A-Za-z0-9._-]+")

private val held = LruCache<String, ImageBitmap>(MARKS_HELD)
private val listed = HashMap<String, Map<String, String>>()
private val listing = Mutex()

private fun Session.bytes(path: String): ByteArray? =
    try {
        fetch(path).execute().use { if (it.isSuccessful) it.body.bytes() else null }
    } catch (_: IOException) {
        null
    }

/** What is at `path`, kept in `file` for when there is no network: the names of the web change with what they hold. */
private fun Session.kept(
    path: String,
    file: File,
    fresh: Boolean = false,
): ByteArray? {
    if (!fresh && file.exists()) return file.readBytes()
    val got = bytes(path) ?: return if (file.exists()) file.readBytes() else null
    file.parentFile?.mkdirs()
    file.writeBytes(got)
    return got
}

/** Which file of the server is the mark of each service. */
private suspend fun Session.marks(folder: File): Map<String, String> =
    listing.withLock {
        listed[server.origin] ?: run {
            val told = kept("/brands/store.json", File(folder, "store.json"), fresh = true)
            val map =
                told?.let {
                    runCatching {
                        Wire.decodeFromString(MapSerializer(String.serializer(), String.serializer()), it.decodeToString())
                    }.getOrNull()
                }
            // Not kept when the server did not answer: it is asked again next time.
            map?.also { listed[server.origin] = it }.orEmpty()
        }
    }

/** The picture of a service of the store (`store/key`) or of a connector added by hand (a path of the server). */
@Composable
private fun picture(
    activity: MainActivity,
    what: String,
): ImageBitmap? {
    val session = activity.graph.session ?: return null
    val name = "${session.server.origin} $what"
    val shown by produceState(held.get(name), name) {
        if (value != null) return@produceState
        value =
            withContext(Dispatchers.IO) {
                val folder = File(activity.cacheDir, "marks")
                val bytes =
                    if (what.startsWith("/")) {
                        session.bytes(what)
                    } else {
                        val path = session.marks(folder)[what]?.takeIf(ASSET::matches)
                        path?.let { session.kept(it, File(folder, it.substringAfterLast('/'))) }
                    }
                bytes?.let { BitmapFactory.decodeByteArray(it, 0, it.size) }?.asImageBitmap()
            }
        value?.let { held.put(name, it) }
    }
    return shown
}

/** As web/src/shop/ServiceMark.svelte: the mark of the company, or else the drawing of a place on the network. */
@Composable
fun ServiceMark(
    activity: MainActivity,
    service: ListedService,
    size: Dp = 42.dp,
) = Marked(picture(activity, service.key), service.address, size)

/** The same, of one added by hand. */
@Composable
fun ConnectorMark(
    activity: MainActivity,
    id: String,
    address: String,
    icon: Boolean,
    size: Dp = 42.dp,
) = Marked(if (icon) picture(activity, "/connectors/$id/icon") else null, address, size)

@Composable
private fun Marked(
    picture: ImageBitmap?,
    address: String,
    size: Dp,
) {
    val colors = LocalColors.current
    if (picture != null) {
        val shape = RoundedCornerShape(ROUNDED_PERCENT)
        Image(picture, contentDescription = null, Modifier.size(size).clip(shape).border(1.dp, colors.line, shape))
    } else {
        BrandMark(brandAt(address), size) { Icon(Icons.globe, colors.muted, size = size, lit = true) }
    }
}
