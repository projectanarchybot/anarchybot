// The colours, letters and words the screens read, all of them from the web.
@file:OptIn(ExperimentalTextApi::class)

package anarchy.shared.look

import anarchy.shared.R
import anarchy.shared.generated.DarkPalette
import anarchy.shared.generated.EnPageWords
import anarchy.shared.generated.EnWords
import anarchy.shared.generated.LetterSize
import anarchy.shared.generated.LightPalette
import anarchy.shared.generated.PageWords
import anarchy.shared.generated.Palette
import anarchy.shared.generated.PtPageWords
import anarchy.shared.generated.PtWords
import anarchy.shared.generated.Words
import androidx.compose.foundation.isSystemInDarkTheme
import androidx.compose.runtime.Composable
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.runtime.staticCompositionLocalOf
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.text.ExperimentalTextApi
import androidx.compose.ui.text.TextStyle
import androidx.compose.ui.text.font.Font
import androidx.compose.ui.text.font.FontFamily
import androidx.compose.ui.text.font.FontVariation
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.em
import androidx.compose.ui.unit.sp

private fun variable(
    resource: Int,
    vararg weights: FontWeight,
) = FontFamily(weights.map { Font(resource, it, variationSettings = FontVariation.Settings(FontVariation.weight(it.weight))) })

val Geist = variable(R.font.geist, FontWeight.Normal, FontWeight.Medium, FontWeight.SemiBold, FontWeight.Bold)
val GeistMono = variable(R.font.geist_mono, FontWeight.Normal, FontWeight.Medium)

/** Titles sit closer, as on the web. */
private const val TITLE_FROM = 20f

fun LetterSize.style(
    color: Color,
    weight: FontWeight = FontWeight.Normal,
    family: FontFamily = Geist,
) = TextStyle(
    color = color,
    fontFamily = family,
    fontWeight = weight,
    fontSize = font.sp,
    lineHeight = line.sp,
    letterSpacing = if (font >= TITLE_FROM) (-0.02f).em else 0.em,
)

val LocalColors = staticCompositionLocalOf { LightPalette }
val LocalWords = staticCompositionLocalOf<Words> { PtWords }

fun wordsOf(language: String): Words = if (language.startsWith("pt")) PtWords else EnWords

/** The colour a bot or an app goes by. */
fun Palette.named(name: String): Color =
    when (name) {
        "orange" -> orange
        "blue" -> blue
        "green" -> green
        "violet" -> violet
        "pink" -> pink
        "yellow" -> yellow
        "red" -> red
        else -> ink
    }

/** The soft ground of a tone, as the web's `bg-*-soft`. */
fun Palette.soft(tone: String): Color =
    when (tone) {
        "orange" -> orangeSoft
        "blue" -> blueSoft
        "green" -> greenSoft
        "violet" -> violetSoft
        "pink" -> pinkSoft
        "yellow" -> yellowSoft
        "red" -> redSoft
        else -> field
    }

/** What is written on that ground. */
fun Palette.inkOf(tone: String): Color =
    when (tone) {
        "orange" -> orangeInk
        "blue" -> blueInk
        "green" -> greenInk
        "violet" -> violetInk
        "pink" -> pinkInk
        "yellow" -> yellowInk
        "red" -> redInk
        else -> ink
    }

/** The words of the pages opened from the apps, read the first time one of them asks. */
fun pageWordsOf(language: String): PageWords = if (language.startsWith("pt")) PtPageWords else EnPageWords

@Composable
fun pageWords(): PageWords = pageWordsOf(LocalWords.current.language)

/** `theme`: `light`, `dark` or `system`. */
@Composable
fun AnarchyTheme(
    theme: String,
    words: Words,
    content: @Composable () -> Unit,
) {
    val dark = theme == "dark" || (theme != "light" && isSystemInDarkTheme())
    CompositionLocalProvider(
        LocalColors provides if (dark) DarkPalette else LightPalette,
        LocalWords provides words,
        content = content,
    )
}
