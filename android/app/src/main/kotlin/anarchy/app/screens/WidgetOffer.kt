// A widget a bot proposes under its answer: what it would say, and the two answers. The phone itself
// asks before putting it on the first screen.
package anarchy.app.screens

import anarchy.app.MainActivity
import anarchy.app.graph
import anarchy.app.ui.Button
import anarchy.app.ui.Look
import anarchy.app.ui.Say
import anarchy.app.widgets.canPin
import anarchy.app.widgets.pin
import anarchy.shared.contract.OfferedWidget
import anarchy.shared.generated.Art
import anarchy.shared.generated.Icons
import anarchy.shared.generated.LetterSizes
import anarchy.shared.glance.Glance
import anarchy.shared.look.Icon
import anarchy.shared.look.LocalColors
import anarchy.shared.look.LocalWords
import anarchy.shared.look.named
import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.sizeIn
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.runtime.Composable
import androidx.compose.runtime.remember
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.testTag
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp

private class Proposed(
    val glance: Glance,
    val art: Art,
    val tone: String,
)

/** The kinds a bot may propose (crates/store/src/types.rs), as their widgets draw themselves. */
private val PROPOSED =
    mapOf(
        "parcel" to Proposed(Glance.Parcel, Icons.`package`, "orange"),
        "bill" to Proposed(Glance.Bill, Icons.receipt, "green"),
        "tasks" to Proposed(Glance.Tasks, Icons.listChecks, "blue"),
        "habit" to Proposed(Glance.Habit, Icons.repeat, "red"),
        "medicine" to Proposed(Glance.Medicine, Icons.pill, "red"),
        "shopping" to Proposed(Glance.Shopping, Icons.shoppingBasket, "orange"),
        "menu" to Proposed(Glance.Menu, Icons.utensils, "pink"),
    )

@Composable
fun WidgetOffer(
    activity: MainActivity,
    messageId: String,
    offered: OfferedWidget,
) {
    val w = LocalWords.current
    val colors = LocalColors.current
    val graph = activity.graph
    val proposed = PROPOSED[offered.kind] ?: return
    val possible = remember { canPin(activity) }
    if (!possible || messageId in graph.choices.answered) return
    Column(verticalArrangement = Arrangement.spacedBy(8.dp)) {
        Column(
            Modifier
                .sizeIn(minWidth = 170.dp, minHeight = 150.dp)
                .background(colors.field, RoundedCornerShape(26.dp))
                .padding(16.dp)
                .testTag("offeredWidget")
                .semantics(mergeDescendants = true) {},
            Arrangement.spacedBy(8.dp),
        ) {
            Icon(proposed.art, colors.named(proposed.tone), size = 40.dp)
            Spacer(Modifier.size(12.dp))
            Say(offered.title, size = LetterSizes.s16, weight = FontWeight.SemiBold)
            Say(offered.text, size = LetterSizes.s13, color = colors.muted)
        }
        Row(Modifier, Arrangement.spacedBy(4.dp)) {
            Button(
                w.app_pinWidget,
                { if (pin(activity, proposed.glance)) graph.choices.answered(messageId) },
                look = Look.Strong,
                height = 44.dp,
            )
            Button(w.app_pinNot, { graph.choices.answered(messageId) }, look = Look.Quiet, height = 44.dp)
        }
    }
}
