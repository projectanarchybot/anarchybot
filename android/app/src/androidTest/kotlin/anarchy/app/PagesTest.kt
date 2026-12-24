// The pages of the apps on an emulator, against a server of their own: one walk in order, which comes
// in and leaves by itself so that it does not matter which walk runs first.
package anarchy.app

import anarchy.shared.things.dollars
import androidx.compose.ui.test.hasAnyAncestor
import androidx.compose.ui.test.hasClickAction
import androidx.compose.ui.test.hasContentDescription
import androidx.compose.ui.test.hasSetTextAction
import androidx.compose.ui.test.hasText
import androidx.compose.ui.test.isDialog
import androidx.compose.ui.test.performScrollTo
import androidx.compose.ui.test.performScrollToNode
import androidx.compose.ui.test.performTextClearance
import androidx.compose.ui.test.performTextInput
import androidx.test.core.app.ActivityScenario
import androidx.test.ext.junit.runners.AndroidJUnit4
import org.junit.Assert.assertTrue
import org.junit.Test
import org.junit.runner.RunWith

@RunWith(AndroidJUnit4::class)
class PagesTest : Walking("pages") {
    @Test
    fun aWalkThroughThePages() {
        graph.guarded = false
        graph.choices.language("pt")
        wall.open()
        ActivityScenario.launch(MainActivity::class.java).use {
            comingIn()
            arrangingTheMenu()
            keepingLists()
            goBack()
            keepingMoneyAndHealth()
            knowingAndKeeping()
            leavingTheBotsAtWork()
            seeingToTheServer()
            changingABot()
            leaving()
        }
    }

    private fun comingIn() {
        await(hasText(words.enter_title))
        enter()
        await(hasText(words.noBot_title))
        tap(hasText(words.createBot))
        makeBot()
        reach(tag("createBot"))
        await(tag("ask"))
        tap(hasText(words.apps["apps"]!!))
        await(hasText(words.appsPage_work))
    }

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

    private fun seeingToTheServer() {
        tap(hasContentDescription(words.settings))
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
        goBack()
        goBack()
        await(hasText(words.appsPage_work))
    }

    private fun changingABot() {
        tap(hasText(words.apps["conversas"]!!))
        tap(hasText("Nina"))
        await(tag("ask"))
        tap(hasText("Nina") and hasClickAction())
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
        tap(hasContentDescription(words.settings))
        node(tag("leave")).performScrollTo()
        press(tag("leave"))
        node(tag("leaveNow")).performScrollTo()
        press(tag("leaveNow"))
        await(hasText(words.enter_title))
    }
}
