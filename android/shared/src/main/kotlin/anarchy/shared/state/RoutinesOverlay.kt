// The routines, the automations and the flows with what the person changed, and that still waits to be sent, already in them.
package anarchy.shared.state

import anarchy.shared.contract.Automation
import anarchy.shared.contract.Flow
import anarchy.shared.contract.Routine
import anarchy.shared.contract.Wire
import kotlinx.serialization.KSerializer
import kotlinx.serialization.json.JsonObject

fun List<Routine>.after(writes: List<Write>): List<Routine> =
    writes.fold(this) { list, write ->
        val fields = write.command.fields
        when (write.command.type) {
            "removeRoutine" -> list.filterNot { it.id == fields.words("id") }
            "putRoutine" -> {
                val put = fields.read("routine", Routine.serializer()) ?: return@fold list
                // What only the server knows stays as it was until it says otherwise.
                list.put(put, { it.id }) { put.copy(next = it.next, off = it.off, state = it.state, runs = it.runs) }
            }
            else -> list
        }
    }

fun List<Automation>.changed(writes: List<Write>): List<Automation> =
    writes.fold(this) { list, write ->
        val fields = write.command.fields
        when (write.command.type) {
            "removeAutomation" -> list.filterNot { it.id == fields.words("id") }
            "setAutomation" -> {
                list.map { if (it.id == fields.words("id")) it.copy(on = fields.yes("on"), proposed = false) else it }
            }
            "putAutomation" -> {
                val put = fields.read("automation", Automation.serializer()) ?: return@fold list
                list.put(put, { it.id }) { before ->
                    put.copy(times = before.times, lastAt = before.lastAt, off = before.off, runs = before.runs)
                }
            }
            else -> list
        }
    }

fun List<Flow>.edited(writes: List<Write>): List<Flow> =
    writes.fold(this) { list, write ->
        val fields = write.command.fields
        when (write.command.type) {
            "removeFlow" -> list.filterNot { it.id == fields.words("id") }
            "acceptFlow" -> list.map { if (it.id == fields.words("id")) it.copy(proposed = false) else it }
            "putFlow" -> {
                val put = Wire.decodeFromJsonElement(Flow.serializer(), fields)
                list.put(put, { it.id }) { put }
            }
            else -> list
        }
    }

private fun <T> JsonObject.read(
    name: String,
    serializer: KSerializer<T>,
): T? = (this[name] as? JsonObject)?.let { runCatching { Wire.decodeFromJsonElement(serializer, it) }.getOrNull() }

/** In the place of the one with the same key, changed by `over`, or at the end. */
private fun <T> List<T>.put(
    new: T,
    key: (T) -> String,
    over: (T) -> T,
): List<T> = if (none { key(it) == key(new) }) this + new else map { if (key(it) == key(new)) over(it) else it }
