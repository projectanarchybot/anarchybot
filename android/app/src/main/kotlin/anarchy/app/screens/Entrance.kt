// Coming in: the address and the six digits, or the drawing of "Entrar em outro aparelho".
package anarchy.app.screens

import anarchy.app.MainActivity
import anarchy.app.graph
import anarchy.app.ui.Button
import anarchy.app.ui.Field
import anarchy.app.ui.Input
import anarchy.app.ui.Look
import anarchy.app.ui.Say
import anarchy.app.ui.Title
import anarchy.shared.generated.LetterSizes
import anarchy.shared.link.Address
import anarchy.shared.link.Entry
import anarchy.shared.link.addressOf
import anarchy.shared.look.GeistMono
import anarchy.shared.look.LocalColors
import anarchy.shared.look.LocalWords
import anarchy.shared.look.Mark
import anarchy.shared.look.named
import android.Manifest
import android.content.pm.PackageManager
import androidx.activity.compose.BackHandler
import androidx.activity.compose.rememberLauncherForActivityResult
import androidx.activity.result.contract.ActivityResultContracts
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.text.input.InputTransformation
import androidx.compose.foundation.verticalScroll
import androidx.compose.runtime.Composable
import androidx.compose.runtime.DisposableEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.shadow
import androidx.compose.ui.platform.testTag
import androidx.compose.ui.semantics.LiveRegionMode
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.liveRegion
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.input.KeyboardType
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.unit.dp
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext

private const val DIGITS = 6

@Composable
fun Entrance(
    activity: MainActivity,
    expired: Boolean,
) {
    DisposableEffect(Unit) {
        activity.secret(true)
        onDispose { activity.secret(false) }
    }
    val graph = activity.graph
    // With a service of accounts, nothing of an address is asked.
    graph.signingIn?.let {
        AccountEntrance(activity, it, expired)
        return
    }
    val w = LocalWords.current
    val scope = rememberCoroutineScope()
    var written by rememberSaveable {
        mutableStateOf(
            graph.keeper
                .server()
                ?.origin
                .orEmpty(),
        )
    }
    var code by rememberSaveable { mutableStateOf("") }
    var wrong by remember { mutableStateOf("") }
    var busy by remember { mutableStateOf(false) }
    var scanning by remember { mutableStateOf(false) }
    var unknown by remember { mutableStateOf<Pair<Address.Good, String>?>(null) }
    var trusted by remember { mutableStateOf<String?>(null) }
    var pairing by remember { mutableStateOf<Address.Good?>(null) }

    fun knock(address: Address.Good) {
        busy = true
        wrong = ""
        scope.launch {
            val door = graph.door(trusted)
            val pair = pairing
            val entry = withContext(Dispatchers.IO) { if (pair == null) door.enter(address, code) else door.follow(pair) }
            busy = false
            when (entry) {
                is Entry.In -> graph.enter(entry.server)
                Entry.Wrong -> {
                    wrong = w.enter_wrong
                    code = ""
                }
                is Entry.Locked -> wrong = w.enter_tooMany(entry.seconds.toInt())
                Entry.Unreachable -> wrong = w.enter_unreachable
                is Entry.Unknown -> unknown = address to entry.print
            }
        }
    }

    fun go(text: String) {
        when (val address = addressOf(text)) {
            Address.Bad -> wrong = w.app_badAddress
            Address.Open -> wrong = w.app_openAddress
            is Address.Good -> {
                pairing = address.takeIf { it.path.startsWith("/enter?") }
                knock(address)
            }
        }
    }

    val camera =
        rememberLauncherForActivityResult(ActivityResultContracts.RequestPermission()) { granted ->
            if (granted) scanning = true else wrong = w.app_noCamera
        }

    if (scanning) {
        BackHandler { scanning = false }
        ScanScreen(
            onRead = {
                scanning = false
                written = it.substringBefore("/enter?")
                go(it)
            },
            onClose = { scanning = false },
        )
        return
    }

    Column(
        Modifier.fillMaxSize().verticalScroll(rememberScrollState()).padding(20.dp),
        Arrangement.Center,
    ) {
        val colors = LocalColors.current
        val shape = RoundedCornerShape(32.dp)
        Column(
            Modifier
                .fillMaxWidth()
                .shadow(2.dp, shape)
                .background(colors.panel, shape)
                .padding(24.dp),
            Arrangement.spacedBy(16.dp),
        ) {
            Mark(colors.ink, colors::named)
            val asked = unknown
            if (asked != null) {
                Title(w.app_printTitle)
                Say(w.app_printText, color = colors.muted)
                Say(asked.second, size = LetterSizes.s16, family = GeistMono)
                Button(
                    w.app_printSame,
                    {
                        trusted = asked.second
                        unknown = null
                        knock(asked.first)
                    },
                    Modifier.fillMaxWidth(),
                    Look.Strong,
                    52.dp,
                )
                Button(w.cancel, { unknown = null }, Modifier.fillMaxWidth(), height = 52.dp)
                return@Column
            }
            Title(w.enter_title)
            Say(if (expired) w.enter_again else w.enter_ask, color = colors.muted)
            Say(w.app_address, size = LetterSizes.s13, color = colors.muted)
            Field(written, { written = it }, w.app_addressHint, Modifier.testTag("address"), keyboard = KeyboardType.Uri)
            CodeBoxes(code) { code = it }
            if (wrong.isNotEmpty()) {
                Say(wrong, Modifier.semantics { liveRegion = LiveRegionMode.Polite }, color = colors.redInk)
            }
            Button(
                w.enter_button,
                {
                    pairing = null
                    go(written)
                },
                Modifier.fillMaxWidth().testTag("enter"),
                Look.Strong,
                52.dp,
                enabled = !busy && written.isNotBlank() && code.length == DIGITS,
            )
            Button(
                w.app_scan,
                {
                    if (activity.checkSelfPermission(Manifest.permission.CAMERA) == PackageManager.PERMISSION_GRANTED) {
                        scanning = true
                    } else {
                        camera.launch(Manifest.permission.CAMERA)
                    }
                },
                Modifier.fillMaxWidth(),
                height = 52.dp,
                enabled = !busy,
            )
        }
    }
}

private val SixDigits =
    InputTransformation {
        val digits = asCharSequence().filter(Char::isDigit).take(DIGITS).toString()
        if (digits != asCharSequence().toString()) replace(0, length, digits)
    }

/** One field drawn as six boxes, so that the keyboard and TalkBack see one thing. */
@Composable
private fun CodeBoxes(
    code: String,
    onChange: (String) -> Unit,
) {
    val colors = LocalColors.current
    val label = LocalWords.current.enter_code
    Input(
        code,
        onChange,
        Modifier.fillMaxWidth().testTag("code").semantics { contentDescription = label },
        keyboard = KeyboardType.NumberPassword,
        filter = SixDigits,
        decorator = {
            Row(Modifier.fillMaxWidth(), Arrangement.spacedBy(6.dp)) {
                repeat(DIGITS) { at ->
                    val shape = RoundedCornerShape(16.dp)
                    Box(
                        Modifier
                            .weight(1f)
                            .heightIn(min = 60.dp)
                            .background(colors.field, shape)
                            .border(if (at == code.length) 2.dp else 1.dp, if (at == code.length) colors.blue else colors.outline, shape),
                        Alignment.Center,
                    ) {
                        Say(
                            code.getOrNull(at)?.toString().orEmpty(),
                            size = LetterSizes.s22,
                            weight = FontWeight.SemiBold,
                            align = TextAlign.Center,
                        )
                    }
                }
            }
        },
    )
}
