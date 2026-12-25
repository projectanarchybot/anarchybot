// The pages of the apps on an emulator, against a server of their own: one walk in order, which comes
// in and leaves by itself so that it does not matter which walk runs first.
package anarchy.app

import anarchy.shared.contract.Commands
import anarchy.shared.contract.SettingsCommands
import anarchy.shared.link.Address
import anarchy.shared.link.Entry
import anarchy.shared.link.addressOf
import anarchy.shared.state.newId
import anarchy.shared.things.dollars
import androidx.compose.ui.semantics.SemanticsActions
import androidx.compose.ui.test.SemanticsMatcher
import androidx.compose.ui.test.hasAnyAncestor
import androidx.compose.ui.test.hasClickAction
import androidx.compose.ui.test.hasContentDescription
import androidx.compose.ui.test.hasSetTextAction
import androidx.compose.ui.test.hasText
import androidx.compose.ui.test.isDialog
import androidx.compose.ui.test.performScrollTo
import androidx.compose.ui.test.performScrollToNode
import androidx.compose.ui.test.performSemanticsAction
import androidx.compose.ui.test.performTextClearance
import androidx.compose.ui.test.performTextInput
import androidx.test.core.app.ActivityScenario
import androidx.test.ext.junit.runners.AndroidJUnit4
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.runBlocking
import kotlinx.serialization.json.JsonObjectBuilder
import kotlinx.serialization.json.add
import kotlinx.serialization.json.buildJsonObject
import kotlinx.serialization.json.jsonPrimitive
import kotlinx.serialization.json.put
import kotlinx.serialization.json.putJsonArray
import kotlinx.serialization.json.putJsonObject
import okhttp3.RequestBody.Companion.toRequestBody
import org.junit.Assert.assertTrue
import org.junit.Test
import org.junit.runner.RunWith
import java.time.LocalDate

@RunWith(AndroidJUnit4::class)
class PagesTest : Walking("pages") {
    private var invitation = ""

    /** What holding opens something on: an answer of a bot, not the top of its conversation. */
    private val held = SemanticsMatcher.keyIsDefined(SemanticsActions.OnLongClick)

    @Test
    fun aWalkThroughThePages() {
        graph.guarded = false
        graph.choices.language("pt")
        wall.open()
        ActivityScenario.launch(MainActivity::class.java).use {
            comingIn()
            havingSomethingToShow()
            arrangingTheMenu()
            keepingLists()
            goBack()
            keepingMoneyAndHealth()
            knowingAndKeeping()
            leavingTheBotsAtWork()
            reportingAnAnswer()
            seeingToTheServer()
            changingABot()
            leaving()
            comingAsAGuestOfTheHouseAndErasingTheAccount()
        }
    }

    private fun comingIn() {
        comeInWithABot()
        tap(hasText(words.apps["apps"]!!))
        await(hasText(words.appsPage_work))
    }

    /** A second bot and things of each kind, so that the pictures show the pages with something on them. */
    private fun havingSomethingToShow() {
        val today = LocalDate.now()
        val money = { cents: Long ->
            buildJsonObject {
                put("cents", cents)
                put("currency", "BRL")
            }
        }
        val things =
            listOf(
                thing("entry", "Detergente", list = "Mercado", everybody = true),
                thing("entry", "Arroz", list = "Mercado", everybody = true),
                thing("expense", "Feira", today.minusMonths(1)) {
                    put("amount", money(25_000))
                    put("category", "market")
                },
                thing("expense", "Ônibus", today) {
                    put("amount", money(1_800))
                    put("category", "transport")
                },
                thing("bill", "Luz", today.plusDays(3)) {
                    put("amount", money(18_990))
                    put("pay_code", "34191.79001 01043.510047")
                },
                thing("subscription", "Música", today.plusDays(10)) {
                    put("amount", money(3_990))
                    put("every", "month")
                    put("used", today.minusMonths(3).toString())
                },
                thing("medicine", "Vitamina D") {
                    put("dose", "1 comprimido")
                    putJsonArray("times") {
                        add("08:00")
                        add("20:00")
                    }
                },
                thing("health", "Dor de cabeça leve", today.minusDays(1)),
            ) +
                listOf(12.0, 13.0, 12.0).mapIndexed { back, value ->
                    thing("health", "12 por 8", today.minusDays(back.toLong())) {
                        put("measure", "pressão")
                        put("value", value)
                    }
                }
        elsewhere { tell(Commands.addBot(newId(), "Rui", "Faz as contas", "leaf", "blue"), *things.toTypedArray()) }
        val session = requireNotNull(graph.session)
        runBlocking {
            session.keepDocument("Roteiro de três dias.txt", "Dia 1: centro.".toRequestBody())
            session.keepDocument("Pousadas em Recife.csv", "Nome,Diária".toRequestBody())
        }
    }

    private fun thing(
        kind: String,
        title: String,
        day: LocalDate? = null,
        list: String = "",
        everybody: Boolean = false,
        data: JsonObjectBuilder.() -> Unit = {},
    ) = Commands.saveItem(
        buildJsonObject {
            put("id", newId())
            put("version", 0)
            put("kind", kind)
            put("title", title)
            day?.let { put("date", it.toString()) }
            if (list.isNotEmpty()) put("list", list)
            if (everybody) put("everybody", true)
            putJsonObject("data", data)
        },
    )

    private fun arrangingTheMenu() {
        picture("apps-todos")
        everythingIsNamed()
        val lists = words.apps["listas"]!!
        press(tag("arrangeApps"))
        picture("apps-arrumar")
        everythingIsNamed()
        press(hasContentDescription(pages.appsPage_putNamed(lists)))
        await(hasContentDescription(pages.appsPage_takeOutNamed(lists)))
        press(tag("arrangeApps"))
        node(tag("searchApps")).performTextInput("lis")
        await(hasText(lists))
        awaitGone(hasText(words.apps["agenda"]!!))
        node(tag("searchApps")).performTextClearance()
    }

    private fun keepingLists() {
        tap(hasText(words.apps["listas"]!!))
        await(hasText(pages.things_readyLists))
        picture("listas")
        everythingIsNamed()
        largeAndBack("listas")
        tap(tag("createList"))
        node(tag("nameText")).performTextInput("Compras")
        press(tag("nameSave"))
        await(hasText(pages.things_emptyList))
        node(tag("listText")).performTextInput("2 pacotes de café, ovos")
        press(tag("listAdd"))
        await(hasText("Café"))
        await(hasText("Ovos"))
        tap(hasContentDescription(pages.things_mark("Ovos")))
        await(hasText(pages.things_inCart))
        picture("lista")
        everythingIsNamed()
        largeAndBack("lista")

        // Written without network: on screen at once, and kept once when it is back.
        wall.shut()
        await(tag("offline"))
        node(tag("listText")).performTextInput("Pão")
        press(tag("listAdd"))
        await(hasText("Pão"))
        wall.open()
        awaitGone(tag("offline"))
        await(hasText("Pão"))
        assertTrue(compose.onAllNodes(hasText("Pão")).fetchSemanticsNodes().size == 1)

        goBack()
        tap(tag("note"))
        node(tag("noteText")).performTextInput("leite na lista Compras")
        picture("anotar")
        everythingIsNamed()
        press(tag("saveNote"))
        tap(hasText("Compras"))
        await(hasText("Leite"))
        goBack()
    }

    /** By the search of the apps, so that it does not matter where the card is. */
    private fun openApp(key: String) {
        val name = words.apps[key]!!
        node(tag("searchApps")).performTextClearance()
        node(tag("searchApps")).performTextInput(name)
        tap(hasText(name) and !hasSetTextAction())
    }

    private fun keepingMoneyAndHealth() {
        openApp("dinheiro")
        press(tag("addMoney"))
        node(tag("thingName")).performTextInput("Padaria")
        node(tag("field-amount")).performScrollTo().performTextInput("12,50")
        reach(tag("saveThing"))
        await(hasText("Padaria"))
        picture("dinheiro")
        everythingIsNamed()
        largeAndBack("dinheiro")
        goBack()

        openApp("saude")
        press(tag("addHealth"))
        // The choice of the form, not the card of the same name on the page under it.
        tap(hasText(pages.things_kinds_name["appointment"]!!) and hasAnyAncestor(isDialog()))
        node(tag("thingName")).performTextInput("Dentista")
        reach(tag("saveThing"))
        await(hasText("Dentista"))
        picture("saude")
        everythingIsNamed()
        goBack()
    }

    private fun knowingAndKeeping() {
        openApp("sobre")
        await(hasText(pages.about_nothingKnown))
        picture("sobre")
        everythingIsNamed()
        tap(hasText(pages.about_forgotten))
        await(hasText(pages.about_nothingForgotten))
        goBack()

        openApp("arquivos")
        press(tag("newFolder"))
        node(tag("nameText")).performTextInput("Contas")
        press(tag("nameSave"))
        await(hasText("Contas"))
        // The folder just made is empty: the picture is of every file.
        tap(hasText(pages.shelf_all))
        await(hasText("Roteiro de três dias"))
        picture("arquivos")
        everythingIsNamed()
        goBack()

        openApp("email")
        await(tag("mailAddress"))
        picture("email-ligar")
        everythingIsNamed()
        goBack()
    }

    private fun leavingTheBotsAtWork() {
        openApp("rotinas")
        await(hasText(pages.routinesPage_none))
        picture("rotinas-vazia")
        everythingIsNamed()
        press(tag("addRoutine"))
        node(tag("formName")).performTextInput("Resumo")
        node(tag("routineTask")).performScrollTo().performTextInput("echo resumo")
        // Nobody is chosen for the person.
        reach(hasContentDescription("${pages.routinesPage_who}: "))
        tap(hasText("Nina"))
        picture("rotina")
        everythingIsNamed()
        tap(hasText(words.form_save))
        goBack()
        await(hasText("Resumo"))
        // With it still on, its bot stands on the line of the day.
        picture("rotinas-dia")
        tap(hasContentDescription(pages.routinesPage_turn("Resumo")))
        await(hasText(pages.routinesPage_paused))
        picture("rotinas")
        everythingIsNamed()
        largeAndBack("rotinas")
        goBack()

        openApp("automacoes")
        await(hasText(pages.automations_none))
        picture("automacoes-vazia")
        everythingIsNamed()
        press(tag("addAutomation"))
        node(tag("formName")).performTextInput("Avisar")
        node(tag("stepTask")).performScrollTo().performTextInput("echo chegou")
        reach(hasContentDescription("${pages.automations_bot}: "))
        tap(hasText("Nina"))
        picture("automacao")
        everythingIsNamed()
        tap(hasText(words.form_save))
        goBack()
        await(hasText("Avisar"))
        picture("automacoes")
        everythingIsNamed()
        goBack()

        openApp("fluxos")
        await(hasText(pages.flows_none))
        picture("fluxos-vazia")
        everythingIsNamed()
        press(tag("addFlow"))
        node(tag("formName")).performTextInput("Viagem")
        node(tag("stepTask")).performScrollTo().performTextInput("echo um")
        reach(hasContentDescription("${pages.flows_agent(1)}: "))
        tap(hasText("Nina"))
        picture("fluxo")
        everythingIsNamed()
        tap(hasText(words.form_save))
        goBack()
        await(hasText("Viagem"))
        picture("fluxos")
        everythingIsNamed()
        goBack()
    }

    /** From the menu of an answer, held, to the card of who takes care of the server. */
    private fun reportingAnAnswer() {
        tap(hasText(words.apps["conversas"]!!))
        tap(hasText("Nina"))
        say("echo bom dia")
        await(hasText("bom dia"))
        node(hasText("Nina") and held).performSemanticsAction(SemanticsActions.OnLongClick)
        tap(hasText(pages.report_menu))
        await(tag("reportSend"))
        picture("denuncia")
        everythingIsNamed()
        reach(tag("reportSend"))
        await(hasText(pages.report_sent))
        tap(hasText(words.close))
        goBack()
        tap(hasText(words.apps["apps"]!!))
        await(hasText(words.appsPage_work))
    }

    private fun seeingToTheServer() {
        tap(hasContentDescription(words.settings))
        node(hasText(pages.report_done)).performScrollTo()
        picture("denuncias")
        everythingIsNamed()
        reach(hasText(pages.report_done))
        awaitGone(hasText(pages.report_done))
        node(tag("changeLimit")).performScrollTo()
        press(tag("changeLimit"))
        node(tag("monthLimit")).performTextInput("20")
        picture("limite")
        everythingIsNamed()
        press(tag("saveLimit"))
        await(hasText(pages.outOf(dollars(20.0, words.language))))
        picture("configuracoes")
        everythingIsNamed()
        largeAndBack("configuracoes")

        node(tag("people")).performScrollTo()
        press(tag("people"))
        node(tag("inviteName")).performTextInput("Bia")
        reach(tag("inviteCreate"))
        await(tag("inviteLink"))
        // Listed below the form, where a lazy page does not build it before it is scrolled to.
        waitOnScreen("the invitation is not listed") {
            runCatching { compose.onNode(tag("peoplePage")).performScrollToNode(hasText("Bia")) }.isSuccess
        }
        everythingIsNamed()
        compose.onNode(tag("peoplePage")).performScrollToNode(hasText(pages.people_invite))
        picture("pessoas")
        goBack()
        goBack()
        await(hasText(words.appsPage_work))
    }

    private fun changingABot() {
        tap(hasText(words.apps["conversas"]!!))
        tap(hasText("Nina"))
        await(tag("ask"))
        tap(hasText("Nina") and hasClickAction() and !held)
        await(tag("botForm"))
        picture("bot")
        everythingIsNamed()
        node(tag("botDoes")).performScrollTo().performTextInput(" sempre")
        tap(hasText(words.form_save))
        await(hasText(pages.form_saved))
        largeAndBack("bot")
        goBack()
        await(tag("ask"))
        goBack()
        tap(hasText(words.apps["apps"]!!))
        await(hasText(words.appsPage_work))
    }

    private fun leaving() {
        elsewhere { invitation = tell(SettingsCommands.invite("Carla", "member")).single()["link"]!!.jsonPrimitive.content }
        tap(hasContentDescription(words.settings))
        node(tag("leave")).performScrollTo()
        press(tag("leave"))
        node(tag("leaveNow")).performScrollTo()
        press(tag("leaveNow"))
        await(hasText(words.enter_title))
    }

    /** By the link of an invitation, as after it is scanned: who takes care of the server has no such card. */
    private fun comingAsAGuestOfTheHouseAndErasingTheAccount() {
        val link = addressOf("$address/enter?${invitation.substringAfter("/enter?")}") as Address.Good
        val entry = runBlocking(Dispatchers.IO) { graph.door().follow(link) } as Entry.In
        instrumentation.runOnMainSync { graph.enter(entry.server) }
        tap(hasContentDescription(words.settings))
        node(tag("eraseAccount")).performScrollTo()
        picture("apagar-conta")
        everythingIsNamed()
        press(tag("eraseAccount"))
        await(hasText(pages.account_sure))
        picture("apagar-conta-confirmar")
        tap(hasText(pages.account_erase) and hasAnyAncestor(isDialog()))
        await(hasText(words.enter_title))
    }
}
