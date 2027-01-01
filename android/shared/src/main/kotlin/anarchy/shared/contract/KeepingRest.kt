// What the server says of a thing and this app has no name for: held under `rest` and written back
// where it was, so that opening and saving is no way to lose it.
package anarchy.shared.contract

import kotlinx.serialization.ExperimentalSerializationApi
import kotlinx.serialization.KSerializer
import kotlinx.serialization.descriptors.elementNames
import kotlinx.serialization.json.JsonElement
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.JsonObjectBuilder
import kotlinx.serialization.json.JsonTransformingSerializer
import kotlinx.serialization.json.jsonObject

private const val REST = "rest"

@OptIn(ExperimentalSerializationApi::class)
open class KeepingRest<T>(
    serializer: KSerializer<T>,
) : JsonTransformingSerializer<T>(serializer) {
    private val named = serializer.descriptor.elementNames.toSet() - REST

    override fun transformDeserialize(element: JsonElement): JsonElement {
        val said = element.jsonObject
        return JsonObject(said.filterKeys { it in named } + (REST to JsonObject(said.filterKeys { it !in named })))
    }

    override fun transformSerialize(element: JsonElement): JsonElement {
        val held = element.jsonObject
        return JsonObject(held - REST + (held[REST] as? JsonObject).orEmpty())
    }
}

/** Writes it back, without what is `told` by the server alone. */
internal fun JsonObjectBuilder.putRest(
    rest: JsonObject,
    told: Set<String> = emptySet(),
) = rest.forEach { (name, value) -> if (name !in told) put(name, value) }
