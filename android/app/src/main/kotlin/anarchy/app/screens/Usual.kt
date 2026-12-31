// What one may ask with a touch after only greeting, as the server finds it in what one asked
// before. Where there is none, nothing shows.
package anarchy.app.screens

import anarchy.app.MainActivity
import anarchy.app.graph
import anarchy.shared.contract.Commands
import anarchy.shared.generated.Icons
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import kotlinx.serialization.json.JsonArray
import kotlinx.serialization.json.jsonPrimitive

@Composable
fun Usual(
    activity: MainActivity,
    conversationId: String,
    greeted: String,
    send: (String) -> Unit,
) {
    var requests by remember(greeted) { mutableStateOf(emptyList<String>()) }
    LaunchedEffect(greeted) {
        activity.graph.tell {
            askOnce(Commands.usual(conversationId)) { reply ->
                requests = (reply.body["usual"] as? JsonArray).orEmpty().map { it.jsonPrimitive.content }
            }
        }
    }
    requests.forEach { Suggestion(Icons.sparkle, it) { send(it) } }
}
