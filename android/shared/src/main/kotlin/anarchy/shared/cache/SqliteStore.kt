// The store of a device: a small database of its own.
package anarchy.shared.cache

import anarchy.shared.contract.Arrangement
import anarchy.shared.contract.Command
import anarchy.shared.contract.Conversation
import anarchy.shared.contract.Home
import anarchy.shared.contract.Wire
import anarchy.shared.contract.Workspace
import anarchy.shared.state.Kept
import anarchy.shared.state.Store
import android.content.ContentValues
import android.content.Context
import android.database.sqlite.SQLiteDatabase
import android.database.sqlite.SQLiteOpenHelper
import kotlinx.serialization.KSerializer
import kotlinx.serialization.json.JsonElement
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.jsonObject
import kotlinx.serialization.json.jsonPrimitive

private const val VERSION = 1
private const val CONVERSATION = "conversation:"
private const val READ = "read:"

class SqliteStore(
    context: Context,
) : SQLiteOpenHelper(context, "seen.db", null, VERSION),
    Store {
    override fun onCreate(db: SQLiteDatabase) {
        db.execSQL("CREATE TABLE seen (name TEXT PRIMARY KEY, json TEXT NOT NULL)")
        db.execSQL("CREATE TABLE outbox (message TEXT PRIMARY KEY, type TEXT NOT NULL, fields TEXT NOT NULL)")
    }

    override fun onUpgrade(
        db: SQLiteDatabase,
        old: Int,
        new: Int,
    ) = Unit

    private fun write(
        name: String,
        json: String,
    ) {
        val row =
            ContentValues().apply {
                put("name", name)
                put("json", json)
            }
        writableDatabase.insertWithOnConflict("seen", null, row, SQLiteDatabase.CONFLICT_REPLACE)
    }

    private fun <T> read(
        serializer: KSerializer<T>,
        where: String,
        value: String,
    ): List<T> =
        readableDatabase.rawQuery("SELECT json FROM seen WHERE name $where ?", arrayOf(value)).use { rows ->
            generateSequence { if (rows.moveToNext()) rows.getString(0) else null }
                .mapNotNull { runCatching { Wire.decodeFromString(serializer, it) }.getOrNull() }
                .toList()
        }

    override fun load() =
        Kept(
            read(Workspace.serializer(), "=", "workspace").firstOrNull(),
            read(Home.serializer(), "=", "home").firstOrNull(),
            read(Conversation.serializer(), "LIKE", "$CONVERSATION%"),
            read(Arrangement.serializer(), "=", "order").firstOrNull(),
            kept(READ).associate { it.removePrefix(READ) to read(JsonElement.serializer(), "=", it).firstOrNull() }.filterNotNullValues(),
        )

    override fun keep(workspace: Workspace) = write("workspace", Wire.encodeToString(Workspace.serializer(), workspace))

    override fun keep(home: Home) = write("home", Wire.encodeToString(Home.serializer(), home))

    override fun keep(conversation: Conversation) =
        write(CONVERSATION + conversation.id, Wire.encodeToString(Conversation.serializer(), conversation))

    override fun keep(order: Arrangement) = write("order", Wire.encodeToString(Arrangement.serializer(), order))

    override fun keep(
        name: String,
        read: JsonElement,
    ) = write(READ + name, read.toString())

    private fun kept(prefix: String): List<String> =
        readableDatabase.rawQuery("SELECT name FROM seen WHERE name LIKE ?", arrayOf("$prefix%")).use { rows ->
            generateSequence { if (rows.moveToNext()) rows.getString(0) else null }.toList()
        }

    override fun keepOnly(conversationIds: Set<String>) {
        kept(CONVERSATION)
            .filter { it.removePrefix(CONVERSATION) !in conversationIds }
            .forEach { writableDatabase.delete("seen", "name = ?", arrayOf(it)) }
    }

    override fun all(): List<Command> =
        readableDatabase.rawQuery("SELECT type, fields, message FROM outbox ORDER BY rowid", null).use { rows ->
            generateSequence {
                if (!rows.moveToNext()) return@generateSequence null
                val fields: JsonObject = Wire.parseToJsonElement(rows.getString(1)).jsonObject
                Command(rows.getString(0), fields, fields["conversationId"]?.jsonPrimitive?.content, rows.getString(2))
            }.toList()
        }

    override fun put(command: Command) {
        val row =
            ContentValues().apply {
                put("message", command.key)
                put("type", command.type)
                put("fields", command.fields.toString())
            }
        writableDatabase.insertWithOnConflict("outbox", null, row, SQLiteDatabase.CONFLICT_IGNORE)
    }

    override fun remove(command: Command) {
        writableDatabase.delete("outbox", "message = ?", arrayOf(command.key.orEmpty()))
    }

    override fun erase() {
        writableDatabase.delete("seen", null, null)
        writableDatabase.delete("outbox", null, null)
    }
}

private fun <K, V : Any> Map<K, V?>.filterNotNullValues(): Map<K, V> = mapNotNull { (key, value) -> value?.let { key to it } }.toMap()
