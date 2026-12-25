// The screens shown in the store (docs/play), in each language of the listing, with invented names.
// Each language has a server of its own, so that what is written on the screen is of that language.
package anarchy.app

import anarchy.shared.contract.Commands
import anarchy.shared.state.newId
import androidx.compose.ui.test.hasText
import androidx.test.core.app.ActivityScenario
import androidx.test.ext.junit.runners.AndroidJUnit4
import kotlinx.serialization.json.put
import kotlinx.serialization.json.putJsonObject
import org.junit.After
import org.junit.Test
import org.junit.runner.RunWith
import java.time.LocalDate

/** What one language writes on the screens: the roles of the bots, what is asked and what is kept. */
class Shown(
    val roles: List<String>,
    val asked: String,
    val answered: String,
    val list: String,
    val items: List<String>,
    val bill: String,
    val currency: String,
)

abstract class StorePictures(
    of: String,
    private val language: String,
    private val shown: Shown,
) : Walking(of) {
    @Test
    fun theScreensOfTheStore() {
        graph.guarded = false
        graph.choices.language(language)
        // The walks before this one may have left a server in the app, and so may this one.
        leave()
        wall.open()
        ActivityScenario.launch(MainActivity::class.java).use {
            await(hasText(words.enter_title))
            enter()
            await(hasText(words.noBot_title))
            seeding()
            say(shown.asked)
            await(hasText(shown.answered, substring = true))
            kept("1-conversa")
            goBack()
            await(tag("ask"))
            kept("2-inicio")
            tap(hasText(words.apps["conversas"]!!))
            await(hasText(words.yourBots))
            kept("3-bots")
            tap(hasText(words.apps["apps"]!!))
            await(hasText(words.appsPage_work))
            kept("4-apps")
            tap(hasText(words.apps["listas"]!!))
            tap(hasText(shown.list))
            await(hasText(shown.items.first()))
            kept("5-lista")
        }
    }

    @After
    fun leave() {
        instrumentation.runOnMainSync { graph.leave() }
    }

    private fun seeding() {
        val bots = listOf("Nina" to ("arch" to "orange"), "Tobias" to ("leaf" to "blue"), "Lia" to ("clover" to "green"))
        val added =
            bots.zip(shown.roles) { (name, look), role -> Commands.addBot(newId(), name, role, look.first, look.second) }
        val items = shown.items.map { thing("entry", it, list = shown.list, everybody = true) }
        val bill =
            thing("bill", shown.bill, LocalDate.now().plusDays(3)) {
                putJsonObject("amount") {
                    put("cents", 18_990)
                    put("currency", shown.currency)
                }
            }
        elsewhere { tell(*(added + items + bill).toTypedArray()) }
        await(tag("ask"))
    }

    private fun kept(name: String) {
        instrumentation.runOnMainSync { graph.choices.theme("light") }
        keepScreen("loja-$language-$name")
    }
}

@RunWith(AndroidJUnit4::class)
class StorePtTest :
    StorePictures(
        "storePt",
        "pt",
        Shown(
            listOf("Ajuda no dia a dia", "Cuida das contas", "Planeja a semana"),
            "Como está a minha semana?",
            "Sua semana está tranquila",
            "Mercado",
            listOf("Café", "Arroz", "Frutas", "Detergente"),
            "Luz",
            "BRL",
        ),
    )

@RunWith(AndroidJUnit4::class)
class StoreEnTest :
    StorePictures(
        "storeEn",
        "en",
        Shown(
            listOf("Helps day to day", "Keeps the bills", "Plans the week"),
            "How is my week looking?",
            "Your week is calm",
            "Groceries",
            listOf("Coffee", "Rice", "Fruit", "Dish soap"),
            "Power",
            "USD",
        ),
    )
