// The routines with what the person changed, and that still waits to be sent, already in them.
package anarchy.shared.state

import anarchy.shared.contract.Routine
import anarchy.shared.contract.Wire
import kotlinx.serialization.json.JsonObject

fun List<Routine>.after(writes: List<Write>): List<Routine> =
    writes.fold(this) { list, write ->
        val fields = write.command.fields
        when (write.command.type) {
            "removeRoutine" -> list.filterNot { it.id == fields.words("id") }
            "putRoutine" -> {
                val plan = fields["routine"] as? JsonObject ?: return@fold list
                val put = runCatching { Wire.decodeFromJsonElement(Routine.serializer(), plan) }.getOrNull() ?: return@fold list
                val before = list.find { it.id == put.id }
                // What only the server knows stays as it was until it says otherwise.
                val whole = put.copy(next = before?.next, off = before?.off, state = before?.state, runs = before?.runs.orEmpty())
                if (before == null) list + whole else list.map { if (it.id == put.id) whole else it }
            }
            else -> list
        }
    }
