// What more than one screen does: ask the server, open the phone, type, and show a face of a bot.
package anarchy.watch.screens

import anarchy.shared.contract.Agent
import anarchy.shared.contract.Command
import anarchy.shared.contract.Wire
import anarchy.shared.look.BotFace
import anarchy.shared.look.LocalWords
import anarchy.shared.look.named
import anarchy.watch.ui.Colors
import android.app.RemoteInput
import android.content.Context
import android.content.Intent
import androidx.activity.compose.rememberLauncherForActivityResult
import androidx.activity.result.contract.ActivityResultContracts
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.produceState
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberUpdatedState
import androidx.compose.ui.unit.Dp
import androidx.core.content.ContextCompat
import androidx.core.net.toUri
import androidx.wear.input.RemoteInputIntentHelper
import androidx.wear.remote.interactions.RemoteActivityHelper
import kotlinx.coroutines.delay
import kotlinx.serialization.KSerializer

private const val TYPED = "typed"
private const val SECOND_MS = 1_000L

@Composable
fun Face(
    bot: Agent,
    size: Dp,
    state: String = "listening",
) = BotFace(bot.shape, Colors.named(bot.color), size = size, state = state)

/** What the server answers in `field`, asked again each time `again` is another. */
@Composable
fun <T> Here.asked(
    field: String,
    serializer: KSerializer<T>,
    again: Any = Unit,
    command: () -> Command,
): T? {
    val held = remember { mutableStateOf<T?>(null) }
    LaunchedEffect(again) {
        val asked = command()
        graph.tell {
            ask(asked) { reply -> reply.body[field]?.let { held.value = Wire.decodeFromJsonElement(serializer, it) } }
        }
    }
    return held.value
}

/** Opens a place of the app on the phone, `#/` or `#/conversa/…`. `failed` when there is no phone to. */
fun openOnPhone(
    context: Context,
    place: String,
    failed: () -> Unit = {},
) {
    val intent =
        Intent(Intent.ACTION_VIEW)
            .addCategory(Intent.CATEGORY_BROWSABLE)
            .setData("anarchybot://open${place.removePrefix("#")}".toUri())
    val asked = RemoteActivityHelper(context).startRemoteActivity(intent)
    asked.addListener({ runCatching { asked.get() }.onFailure { failed() } }, ContextCompat.getMainExecutor(context))
}

/** The keyboard or the voice of the system, for a short text. What is given back asks for it. */
@Composable
fun typing(
    label: String,
    written: (String) -> Unit,
): () -> Unit {
    val after by rememberUpdatedState(written)
    val launcher =
        rememberLauncherForActivityResult(ActivityResultContracts.StartActivityForResult()) { result ->
            val typed =
                result.data
                    ?.let(RemoteInput::getResultsFromIntent)
                    ?.getCharSequence(TYPED)
                    ?.toString()
            typed?.takeIf { it.isNotBlank() }?.let(after)
        }
    return {
        val intent = RemoteInputIntentHelper.createActionRemoteInputIntent()
        RemoteInputIntentHelper.putRemoteInputsExtra(intent, listOf(RemoteInput.Builder(TYPED).setLabel(label).build()))
        launcher.launch(intent)
    }
}

/** How long since `from`, as `2:14`, counted on the screen. */
@Composable
fun since(from: Long): String {
    val seconds by
        produceState((System.currentTimeMillis() - from) / SECOND_MS, from) {
            while (true) {
                value = (System.currentTimeMillis() - from) / SECOND_MS
                delay(SECOND_MS)
            }
        }
    return clock(seconds)
}

fun clock(seconds: Long): String = "%d:%02d".format(seconds / 60, seconds % 60)

/** The name of an app of the web, as the web says it. */
@Composable
fun appName(key: String): String = LocalWords.current.apps[key] ?: key
