// What the app says of times and of the steps of a bot, in the words of the web.
package anarchy.app.ui

import anarchy.shared.contract.Doing
import anarchy.shared.generated.Words
import anarchy.shared.look.LocalWords
import android.text.format.DateFormat
import android.text.format.DateUtils
import androidx.compose.runtime.Composable
import androidx.compose.ui.platform.LocalContext
import java.util.Date
import java.util.Locale
import kotlin.math.roundToInt

fun Words.step(
    kind: String,
    form: Int = 0,
): String = step[kind]?.getOrNull(form) ?: kind

fun Words.doing(step: Doing): String = "${step(step.kind)} ${step.target}".trim()

fun Words.request(kind: String): String = if (kind == "press") mayISend else requestNames[kind] ?: kind

/** How long a step took, as the web writes it. */
fun took(ms: Long): String {
    val total = (ms / 1000.0).roundToInt()
    return when {
        ms < 10_000 -> String.format(Locale.getDefault(), "%.1f s", ms / 1000.0)
        total < 60 -> "$total s"
        total % 60 == 0 -> "${total / 60} min"
        else -> "${total / 60} min ${total % 60} s"
    }
}

/** The hour for today, "ontem" for the day before and the date for the rest. */
@Composable
fun whenOf(at: Long): String {
    val context = LocalContext.current
    val date = Date(at)
    return when {
        at <= 0 -> ""
        DateUtils.isToday(at) -> DateFormat.getTimeFormat(context).format(date)
        DateUtils.isToday(at + DateUtils.DAY_IN_MILLIS) -> LocalWords.current.yesterday
        else -> DateFormat.getDateFormat(context).format(date)
    }
}

/** When something of the past was: "Hoje, 14:33", "Ontem, 09:10", or the day when farther. */
@Composable
fun writtenAt(at: Long): String {
    val w = LocalWords.current
    val day =
        when {
            DateUtils.isToday(at) -> w.today
            DateUtils.isToday(at + DateUtils.DAY_IN_MILLIS) -> w.yesterday
            else -> return DateUtils.formatDateTime(LocalContext.current, at, DateUtils.FORMAT_SHOW_DATE or DateUtils.FORMAT_ABBREV_MONTH)
        }
    return "${day.replaceFirstChar(Char::uppercase)}, ${DateFormat.getTimeFormat(LocalContext.current).format(Date(at))}"
}
