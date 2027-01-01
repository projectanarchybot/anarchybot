// Coming in through the account: the e-mail and the password, the wait for the person to say it is
// them, and the computers when there is more than one to open. Nothing of an address is asked.
package anarchy.app.screens

import anarchy.app.MainActivity
import anarchy.app.graph
import anarchy.app.ui.Button
import anarchy.app.ui.Field
import anarchy.app.ui.Look
import anarchy.app.ui.Say
import anarchy.app.ui.Tag
import anarchy.app.ui.Title
import anarchy.shared.generated.Icons
import anarchy.shared.generated.LetterSizes
import anarchy.shared.generated.Words
import anarchy.shared.link.Computer
import anarchy.shared.link.Said
import anarchy.shared.link.Why
import anarchy.shared.look.Icon
import anarchy.shared.look.LocalColors
import anarchy.shared.look.LocalWords
import anarchy.shared.look.Mark
import anarchy.shared.look.named
import anarchy.shared.look.pageWords
import anarchy.shared.state.Problem
import anarchy.shared.state.SigningIn
import anarchy.shared.state.Step
import anarchy.shared.things.dayOfMonthSaid
import androidx.activity.compose.BackHandler
import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ColumnScope
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.verticalScroll
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.collectAsState
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.autofill.ContentType
import androidx.compose.ui.draw.clip
import androidx.compose.ui.focus.onFocusChanged
import androidx.compose.ui.platform.LocalAutofillManager
import androidx.compose.ui.platform.testTag
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.contentType
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.input.KeyboardType
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.unit.dp
import java.time.Instant
import java.time.LocalDate
import java.time.ZoneId
import java.time.format.DateTimeFormatter

private val CLOCK = DateTimeFormatter.ofPattern("HH:mm")

/** `expired`: the server no longer knows this device, so the account of before is let go of. */
@Composable
fun AccountEntrance(
    activity: MainActivity,
    signing: SigningIn,
    expired: Boolean,
) {
    LaunchedEffect(signing) { if (expired) signing.expired() else signing.resume() }
    val step by signing.step.collectAsState()
    val autofill = LocalAutofillManager.current
    // Past the password, whoever keeps passwords on the phone may offer to keep this one.
    LaunchedEffect(step == Step.Looking) { if (step == Step.Looking) autofill?.commit() }

    when (val now = step) {
        is Step.Form -> Form(activity, signing, now, expired)
        Step.Looking -> Page {}
        is Step.Choose -> Servers(signing, now)
        is Step.Waiting -> Waiting(signing, now)
    }
}

/** The mark and the name on top, as every screen of the account. */
@Composable
private fun Page(content: @Composable ColumnScope.() -> Unit) {
    val colors = LocalColors.current
    Column(Modifier.fillMaxSize().verticalScroll(rememberScrollState()).padding(20.dp), Arrangement.spacedBy(14.dp)) {
        Row(
            Modifier.padding(top = 20.dp, bottom = 10.dp),
            Arrangement.spacedBy(10.dp),
            Alignment.CenterVertically,
        ) {
            Mark(colors.ink, colors::named, size = 36.dp)
            Say("anarchy", size = LetterSizes.s18, weight = FontWeight.SemiBold)
        }
        content()
    }
}

@Composable
private fun Form(
    activity: MainActivity,
    signing: SigningIn,
    form: Step.Form,
    expired: Boolean,
) {
    val w = LocalWords.current
    val colors = LocalColors.current
    var email by rememberSaveable { mutableStateOf(form.email) }
    // Never saved with the screen.
    var password by remember { mutableStateOf("") }
    val ready = !form.busy && email.isNotBlank() && password.isNotEmpty()

    fun go() {
        if (ready) signing.signIn(email, password)
    }

    fun site(page: String) {
        activity.graph.account?.let { open(activity, "${it.at()}/#$page") }
    }

    Page {
        Title(w.app_account_title)
        Say(if (expired) w.app_account_again else w.app_account_note, color = colors.muted)
        Entry(w.app_account_email, email, ContentType.EmailAddress, KeyboardType.Email, "email") { email = it }
        Entry(w.app_account_password, password, ContentType.Password, KeyboardType.Password, "password", ::go) {
            password = it
        }
        Failure(said(w, form.problem))
        Button(w.app_account_signIn, ::go, Modifier.fillMaxWidth().testTag("enter"), Look.Strong, 52.dp, ready)
        Button(w.app_account_create, { site("sign-up") }, Modifier.fillMaxWidth(), height = 52.dp)
        Button(w.app_account_forgot, { site("forgot") }, Modifier.fillMaxWidth(), Look.Quiet)
    }
}

/** A field with its name above, which says its kind to whoever keeps passwords on the phone. */
@Composable
private fun Entry(
    label: String,
    value: String,
    kind: ContentType,
    keyboard: KeyboardType,
    tag: String,
    onDone: (() -> Unit)? = null,
    onChange: (String) -> Unit,
) {
    val colors = LocalColors.current
    var focused by rememberSaveable { mutableStateOf(false) }
    Column(verticalArrangement = Arrangement.spacedBy(8.dp)) {
        Say(label, size = LetterSizes.s13)
        Field(
            value,
            onChange,
            "",
            Modifier.testTag(tag).onFocusChanged { focused = it.isFocused }.semantics { contentType = kind },
            keyboard = keyboard,
            onDone = onDone,
            ring = if (focused) colors.blue else colors.outline,
            hidden = keyboard == KeyboardType.Password,
            boxed = true,
            label = label,
        )
    }
}

@Composable
private fun Waiting(
    signing: SigningIn,
    now: Step.Waiting,
) {
    val w = LocalWords.current
    val pages = pageWords()
    val colors = LocalColors.current
    BackHandler { signing.cancel() }
    Column(Modifier.fillMaxSize()) {
        // The page keeps its own margins, and the button the same ones.
        Column(Modifier.weight(1f)) {
            Page {
                Column(
                    Modifier.fillMaxWidth().padding(top = 80.dp),
                    Arrangement.spacedBy(14.dp),
                    Alignment.CenterHorizontally,
                ) {
                    Icon(Icons.mail, colors.blue, size = 64.dp, lit = true)
                    Spacer(Modifier.height(6.dp))
                    Title(if (now.byMail) w.app_account_mailTitle else pages.door_title, size = LetterSizes.s22)
                    val text =
                        if (now.byMail) {
                            w.app_account_mailText(now.email)
                        } else {
                            "${pages.door_ask(now.computer)} ${w.app_account_entersAlone}"
                        }
                    Say(text, color = colors.muted, align = TextAlign.Center)
                }
            }
        }
        Button(w.cancel, signing::cancel, Modifier.fillMaxWidth().padding(20.dp), height = 52.dp)
    }
}

@Composable
private fun Servers(
    signing: SigningIn,
    now: Step.Choose,
) {
    val w = LocalWords.current
    val colors = LocalColors.current
    Page {
        Title(w.app_account_servers)
        Failure(said(w, now.problem))
        if (now.computers.isEmpty() && now.problem == null) Say(w.app_account_none, color = colors.muted)
        now.computers.forEach { computer ->
            val opening = now.opening == computer.id
            // The block of the drawing, flat and of the colour of a field, not a card that stands out.
            Row(
                Modifier
                    .testTag("computer")
                    .fillMaxWidth()
                    .clip(RoundedCornerShape(18.dp))
                    .background(colors.field)
                    .clickable(enabled = computer.online && now.opening == null, role = Role.Button) { signing.choose(computer) }
                    .padding(14.dp),
                Arrangement.spacedBy(12.dp),
                Alignment.CenterVertically,
            ) {
                Icon(Icons.monitor, colors.green, size = 36.dp, lit = true)
                Column(Modifier.weight(1f)) {
                    Say(computer.label, weight = FontWeight.SemiBold)
                    Say(standing(w, computer), size = LetterSizes.s13, color = colors.muted)
                }
                when {
                    !computer.online -> Tag(w.app_account_off)
                    !opening -> Icon(Icons.chevronRight, colors.muted, size = 18.dp)
                }
            }
        }
    }
}

/** "Ligado agora", or since when it is off. */
private fun standing(
    w: Words,
    computer: Computer,
): String {
    if (computer.online) return w.app_account_on
    val seen = computer.seenAt?.let { Instant.ofEpochMilli(it).atZone(ZoneId.systemDefault()) } ?: return w.app_account_off
    val time = CLOCK.format(seen)
    val today = LocalDate.now()
    val since =
        when (seen.toLocalDate()) {
            today -> time
            today.minusDays(1) -> w.app_account_yesterdayAt(time)
            else -> w.dayOfMonthSaid(seen.toLocalDate())
        }
    return w.app_account_offSince(since)
}

@Composable
private fun said(
    w: Words,
    problem: Problem?,
): String {
    val pages = pageWords()
    return when (problem) {
        null -> ""
        Problem.Refused -> pages.door_refused_ask
        Problem.Over -> w.app_account_over
        is Problem.Failed -> w.accountSaid(problem.said)
    }
}

/** Why the site of the account did not do what was asked of it. */
internal fun Words.accountSaid(failed: Said.Failed): String =
    when (failed.why) {
        Why.Wrong -> app_account_wrong
        Why.Unverified -> app_account_unverified
        Why.TooMany -> enter_tooMany(failed.wait.toInt())
        Why.SignedOut -> app_account_again
        Why.Away -> app_account_away
        Why.Closed -> app_account_closed
        Why.Offline -> app_account_offline
    }
