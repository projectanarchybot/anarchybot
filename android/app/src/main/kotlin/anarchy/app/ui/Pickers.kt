// The day and the hour, asked with the pickers of the system in the theme on screen.
package anarchy.app.ui

import anarchy.shared.generated.DarkPalette
import anarchy.shared.look.LocalColors
import android.app.DatePickerDialog
import android.app.TimePickerDialog
import android.text.format.DateFormat
import androidx.compose.runtime.Composable
import androidx.compose.ui.platform.LocalContext
import java.time.LocalDate
import java.time.LocalTime

@Composable
private fun pickerTheme(): Int =
    if (LocalColors.current === DarkPalette) {
        android.R.style.Theme_Material_Dialog_Alert
    } else {
        android.R.style.Theme_Material_Light_Dialog_Alert
    }

/** Opens the calendar on `day`, `YYYY-MM-DD`, or on today without one. */
@Composable
fun dayPicker(
    day: String,
    chosen: (String) -> Unit,
): () -> Unit {
    val context = LocalContext.current
    val theme = pickerTheme()
    return {
        val from = runCatching { LocalDate.parse(day) }.getOrNull() ?: LocalDate.now()
        DatePickerDialog(
            context,
            theme,
            { _, year, month, date -> chosen(LocalDate.of(year, month + 1, date).toString()) },
            from.year,
            from.monthValue - 1,
            from.dayOfMonth,
        ).show()
    }
}

/** Opens the clock on `time`, `HH:MM`, or on the next hour without one. */
@Composable
fun timePicker(
    time: String,
    chosen: (String) -> Unit,
): () -> Unit {
    val context = LocalContext.current
    val theme = pickerTheme()
    return {
        val from = runCatching { LocalTime.parse(time) }.getOrNull() ?: LocalTime.of((LocalTime.now().hour + 1) % 24, 0)
        TimePickerDialog(
            context,
            theme,
            { _, hour, minute -> chosen(LocalTime.of(hour, minute).toString()) },
            from.hour,
            from.minute,
            DateFormat.is24HourFormat(context),
        ).show()
    }
}
