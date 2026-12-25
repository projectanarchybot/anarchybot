// The files of bots the person chose, made ready on the phone before anything is sent
// (web/src/sharing/sources.ts and attached.ts).
package anarchy.shared.things

import anarchy.shared.contract.BotSource
import anarchy.shared.contract.Wire
import kotlinx.serialization.json.JsonArray
import kotlinx.serialization.json.JsonElement
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.JsonPrimitive
import java.util.Base64

/** As the server holds them to, once what the attachments of skills hold is out. */
private const val LARGEST_READ = 400_000

/** With the attachments in: what the files of bots may carry of them, written as text. */
const val LARGEST_BOT_FILES = 42_000_000L
private const val MOST_FILES = 100

/** Only texts of the formats that are read, out of what a folder of another program has. */
private val READ = Regex("""\.(json|md)$""", RegexOption.IGNORE_CASE)
private val NOT_THEIRS = Regex("""(^|/)(node_modules|\.git)/""")
private val NOTE = Regex("""^\s*([-*•]|\d+[.)])\s+\S""")

fun isBotFile(path: String): Boolean = READ.containsMatchIn(path) && !NOT_THEIRS.containsMatchIn(path)

/** What the attachment of a skill holds, to be kept on the server before the file is accepted. */
class Attached(
    val name: String,
    val data: String,
) {
    /** Which file kept here it is, once it is. */
    var id: String? = null

    fun bytes(): ByteArray = Base64.getDecoder().decode(data)
}

/** One file of bots without what its attachments hold, and how to put them back as kept here. */
class Slim(
    val source: BotSource,
    val carried: List<Attached> = emptyList(),
    private val written: () -> BotSource = { source },
) {
    /** With the ids of what was kept. */
    fun kept(): BotSource = written()
}

private fun JsonElement?.objects(): List<JsonObject> = (this as? JsonArray)?.filterIsInstance<JsonObject>().orEmpty()

fun slim(source: BotSource): Slim {
    if (!source.path.lowercase().endsWith(".json")) return Slim(source)
    // Not one of ours: the server says so.
    val read =
        runCatching { Wire.parseToJsonElement(source.text.removePrefix("\uFEFF")) as JsonObject }.getOrNull() ?: return Slim(source)
    val carried = mutableListOf<Attached>()
    // Every entry of an attachment, with what it held where it held something.
    val entries = mutableMapOf<JsonObject, Attached?>()

    fun gather(one: JsonObject) =
        one["skills"].objects().forEach { skill ->
            skill["files"].objects().forEach { entry ->
                val name = (entry["name"] as? JsonPrimitive)?.content.orEmpty()
                val data = (entry["data"] as? JsonPrimitive)?.takeIf { it.isString }?.content
                entries[entry] = data?.let { Attached(name, it) }?.also { carried += it }
            }
        }
    gather(read)
    read["bots"].objects().forEach(::gather)

    // Which file kept here it is, only this phone says.
    fun rewrite(element: JsonElement): JsonElement =
        when (element) {
            is JsonArray -> JsonArray(element.map(::rewrite))
            is JsonObject -> {
                val kept = if (element in entries) element.filterKeys { it != "data" && it != "id" } else element
                val id = entries[element]?.id?.let { "id" to JsonPrimitive(it) }
                JsonObject(kept.mapValues { rewrite(it.value) } + listOfNotNull(id))
            }
            else -> element
        }

    fun written() = BotSource(source.path, rewrite(read).toString())
    return Slim(written(), carried, ::written)
}

/** Why the files chosen cannot be read, a key of the words, or nothing. */
fun problemOfBotFiles(
    paths: List<String>,
    bytes: Long,
): String? =
    when {
        paths.isEmpty() -> "notOurs"
        paths.size > MOST_FILES -> "tooMany"
        bytes > LARGEST_BOT_FILES -> "tooBig"
        else -> null
    }

/** Whether what is left of the files to be read is more than the server takes. */
fun tooBigToRead(files: List<Slim>): Boolean {
    val bytes =
        files.sumOf {
            it.source.text
                .encodeToByteArray()
                .size
                .toLong()
        }
    return bytes > LARGEST_READ
}

/** How many notes a text of memory lists. */
fun notesIn(memories: String): Int = memories.lines().count { NOTE.containsMatchIn(it) }
