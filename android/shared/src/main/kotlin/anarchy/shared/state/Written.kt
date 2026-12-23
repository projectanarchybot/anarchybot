// What a command says of the message of the person it carries.
package anarchy.shared.state

import anarchy.shared.contract.Command
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.JsonPrimitive

private fun Command.written(name: String): String? = ((fields["message"] as? JsonObject)?.get(name) as? JsonPrimitive)?.content

fun Command.messageId(): String? = written("id")

fun Command.messageText(): String? = written("text")
