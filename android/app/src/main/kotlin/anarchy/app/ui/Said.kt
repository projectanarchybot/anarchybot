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

fun Words.step(
    kind: String,
    form: Int = 0,
): String = step[kind]?.getOrNull(form) ?: kind

fun Words.doing(step: Doing): String = "${step(step.kind)} ${step.target}".trim()

fun Words.request(kind: String): String = if (kind == "press") mayISend else requestNames[kind] ?: kind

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
