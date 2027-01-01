// A service a bot offers under its answer, linked through the same sheet as in the store
// (web/src/shop/ServiceOfferCard.svelte).
package anarchy.app.screens

import anarchy.app.MainActivity
import anarchy.app.graph
import anarchy.app.ui.Button
import anarchy.app.ui.Card
import anarchy.app.ui.Look
import anarchy.app.ui.Say
import anarchy.shared.contract.ServiceOffer
import anarchy.shared.contract.StoreCommands
import anarchy.shared.generated.Icons
import anarchy.shared.generated.LetterSizes
import anarchy.shared.look.LocalColors
import anarchy.shared.look.pageWords
import anarchy.shared.state.PageQuestions
import anarchy.shared.state.TeamState
import anarchy.shared.things.saidIn
import anarchy.shared.things.withList
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.testTag
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp

@Composable
fun ServiceOfferCard(
    activity: MainActivity,
    state: TeamState,
    conversationId: String,
    offer: ServiceOffer,
) {
    val pages = pageWords()
    val colors = LocalColors.current
    val tongue = tongue()
    val data = shopData(tongue) ?: return
    LaunchedEffect(Unit) { activity.graph.tell { read(PageQuestions.settings) } }
    val service =
        data.table.services
            .withList(state.settings()?.store)
            .find { it.key == offer.service } ?: return

    fun answer(link: Boolean) = activity.graph.tell { askOnce(StoreCommands.answerServiceOffer(conversationId, offer.messageId, link)) {} }
    Column(Modifier.fillMaxWidth().testTag("serviceOffer"), Arrangement.spacedBy(8.dp)) {
        Card {
            Row(horizontalArrangement = Arrangement.spacedBy(12.dp), verticalAlignment = Alignment.CenterVertically) {
                ServiceMark(activity, service)
                Column(Modifier.weight(1f)) {
                    Say(service.name, weight = FontWeight.SemiBold, lines = 1)
                    Say(service.saidIn(tongue, data.said).firstOrNull().orEmpty(), size = LetterSizes.s13, color = colors.muted)
                }
            }
            if (state.participates) {
                Row(Modifier.fillMaxWidth(), Arrangement.SpaceBetween) {
                    Button(pages.shop_notNow, { answer(false) }, look = Look.Quiet, height = 44.dp)
                    val said = pages.shop_offered(service.name)
                    Button(
                        pages.shop_link,
                        {
                            answer(true)
                            activity.graph.linking.open(Opened(service.key, conversationId))
                        },
                        Modifier.semantics { contentDescription = said },
                        Look.Strong,
                        44.dp,
                    )
                }
            }
        }
        Note(Icons.shield, pages.shop_goesOn)
    }
}
