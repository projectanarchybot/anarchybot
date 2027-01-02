// The names the settings give by a key: of a card and of how often the main bot offers; and what every
// line of theirs shares.
package anarchy.app.screens

import anarchy.shared.generated.PageWords
import anarchy.shared.things.SettingsCard
import androidx.compose.ui.Modifier
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.unit.dp

/** How many offers a day each choice lets through, as the server counts them. */
private val TIMES = mapOf("calm" to 1, "normal" to 3, "active" to 6)

internal val REACHES = TIMES.keys.toList()

internal fun timesOf(reach: String) = TIMES[reach] ?: 0

internal fun PageWords.reachName(reach: String) =
    when (reach) {
        "calm" -> offering_calm
        "active" -> offering_active
        else -> offering_normal
    }

/** As `titleOf` of web/src/settings/findable.ts. */
internal fun PageWords.titleOf(card: SettingsCard): String =
    when (card) {
        SettingsCard.VOCE -> youCard_title
        SettingsCard.AUSENTE -> outOfOffice_title
        SettingsCard.MODO -> mode_title
        SettingsCard.REGRAS -> rules_title
        SettingsCard.FEITOS -> deeds_title
        else -> settingsPage_groups[card.key].orEmpty()
    }

/** The least a button inside a line may be. */
internal val BUTTON = 48.dp

/** What a screen reader says of a button, where its word alone does not say of what. */
internal fun Modifier.described(label: String) = semantics { contentDescription = label }
