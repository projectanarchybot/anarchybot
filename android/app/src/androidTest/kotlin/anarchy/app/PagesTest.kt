// The pages of the apps on an emulator, against a server of their own: one walk in order, which comes
// in and leaves by itself so that it does not matter which walk runs first.
package anarchy.app

import anarchy.shared.contract.Command
import anarchy.shared.contract.Commands
import anarchy.shared.contract.PageCommands
import anarchy.shared.link.Server
import anarchy.shared.state.newId
import anarchy.shared.things.SettingsSection
import anarchy.shared.things.dollars
import anarchy.testing.until
import androidx.compose.ui.semantics.SemanticsActions
import androidx.compose.ui.test.SemanticsMatcher
import androidx.compose.ui.test.hasAnyAncestor
import androidx.compose.ui.test.hasClickAction
import androidx.compose.ui.test.hasContentDescription
import androidx.compose.ui.test.hasSetTextAction
import androidx.compose.ui.test.hasText
import androidx.compose.ui.test.isDialog
import androidx.compose.ui.test.isOff
import androidx.compose.ui.test.isOn
import androidx.compose.ui.test.isSelected
import androidx.compose.ui.test.isToggleable
import androidx.compose.ui.test.performScrollTo
import androidx.compose.ui.test.performScrollToNode
import androidx.compose.ui.test.performSemanticsAction
import androidx.compose.ui.test.performTextClearance
import androidx.compose.ui.test.performTextInput
import androidx.test.core.app.ActivityScenario
import androidx.test.ext.junit.runners.AndroidJUnit4
import kotlinx.coroutines.runBlocking
import kotlinx.serialization.json.add
import kotlinx.serialization.json.buildJsonObject
import kotlinx.serialization.json.jsonObject
import kotlinx.serialization.json.jsonPrimitive
import kotlinx.serialization.json.put
import kotlinx.serialization.json.putJsonArray
import okhttp3.RequestBody.Companion.toRequestBody
import org.junit.Assert.assertTrue
import org.junit.Test
import org.junit.runner.RunWith
import java.time.LocalDate

@RunWith(AndroidJUnit4::class)
class PagesTest : Walking("pages") {
    private lateinit var guest: Server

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
            seeingToTheServer(it)
            changingABot()
            rewritingALetter()
            onlyLooking()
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
        callingFromOutside()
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
        waitingForWhatDoesNotCome()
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

    /** The address and the secret of one called from outside, and no command to type, even with everything shown. */
    private fun callingFromOutside() {
        advanced(true)
        tap(hasText("Resumo"))
        reach(hasText(pages.routinesPage_kinds_call))
        tap(hasText(words.form_save))
        await(hasText(pages.routinesPage_shownOnce))
        // No picture: a screen with a secret refuses to be captured.
        awaitGone(hasText("curl", substring = true))
        goBack()
        advanced(false)
    }

    private fun advanced(on: Boolean) {
        elsewhere { tell(Command("setMode", buildJsonObject { put("advanced", on) })) }
        until("the advanced mode did not change") { state?.advanced == on }
    }

    /** What it would have done with the past, gathering what comes, and waiting for what does not. */
    private fun waitingForWhatDoesNotCome() {
        tap(hasText("Avisar"))
        reach(hasText(pages.automations_past))
        await(tag("pastCount"))
        picture("automacao-passado")
        everythingIsNamed()
        device.pressBack()
        val more = hasContentDescription(pages.automations_more(pages.automations_when))
        reach(more)
        tap(hasText(pages.automations_gather))
        node(hasText(pages.automations_once)).performScrollTo()
        picture("automacao-juntar")
        reach(more)
        tap(hasText(pages.automations_ifMissing))
        node(hasText(pages.automations_monthDay("5"))).performScrollTo()
        assertTrue(compose.onAllNodes(hasText(pages.automations_once)).fetchSemanticsNodes().isEmpty())
        picture("automacao-se-nao")
        everythingIsNamed()
        largeAndBack("automacao")
        goBack()
        tap(hasText(pages.form_discard))
        await(hasText("Avisar"))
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

    private fun seeingToTheServer(screen: ActivityScenario<MainActivity>) {
        tap(hasContentDescription(words.settings))
        await(tag("settingsEntry"))
        picture("ajustes")
        everythingIsNamed()
        largeAndBack("ajustes")
        openSection("servidor")
        node(hasText(pages.report_done)).performScrollTo()
        picture("denuncias")
        everythingIsNamed()
        reach(hasText(pages.report_done))
        awaitGone(hasText(pages.report_done))
        goBack()
        openSection("provedores")
        node(tag("changeLimit")).performScrollTo()
        press(tag("changeLimit"))
        node(tag("monthLimit")).performTextInput("20")
        // The sheet of the settings is there again, with what was typed.
        screen.recreate()
        await(tag("monthLimit") and hasText("20"))
        picture("limite")
        everythingIsNamed()
        press(tag("saveLimit"))
        await(hasText(pages.outOf(dollars(20.0, words.language))))
        picture("configuracoes")
        everythingIsNamed()
        largeAndBack("configuracoes")
        goBack()
        picturingEverySection()
        awayAndBack()
        askingOfTheBots()
        tryingTheChannels()
        keepingThings()
        keepingTheBotsGoing()
        seeingToTheMachine()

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
        compose.onNode(tag("peoplePage")).performScrollToNode(hasText("Bia"))
        picture("pessoas-convites")
        dividingWithAnother()
        goBack()
        await(hasText(words.appsPage_work))
    }

    /** From the way into the settings and back to it. */
    private fun picturingEverySection() {
        val sections = SettingsSection.entries.filter { it != SettingsSection.PESSOAS }
        for (section in sections) {
            openSection(section.key)
            await(tag("settings-${section.key}"))
            picture("ajustes-${section.key}")
            everythingIsNamed()
            goBack()
        }
    }

    /** Closes the sheet on top by its own button. */
    private fun close() = reach(hasText(words.close))

    private fun awayAndBack() {
        openSection("perfil")
        reach(tag("setAway"))
        await(tag("startAway"))
        picture("ausencia-escolher")
        everythingIsNamed()
        reach(tag("startAway"))
        await(tag("comeBack"))
        node(tag("comeBack")).performScrollTo()
        picture("ausencia")
        reach(tag("comeBack"))
        await(tag("setAway"))
        goBack()
    }

    private fun askingOfTheBots() {
        val rule = "Responder em frases curtas"
        openSection("permissoes")
        node(tag("ruleText")).performScrollTo()
        node(tag("ruleText")).performTextInput(rule)
        reach(tag("addRule"))
        val remove = hasContentDescription(pages.rules_remove(rule))
        await(remove)
        node(remove).performScrollTo()
        picture("permissoes-regra")
        everythingIsNamed()
        reach(remove)
        awaitGone(remove)
        node(hasText(pages.deeds_title)).performScrollTo()
        picture("permissoes-feitos")
        largeAndBack("permissoes")
        goBack()
    }

    private fun tryingTheChannels() {
        openSection("avisos")
        press(tag("testNotices"))
        val here = pages.notices_thisPhone.lowercase()
        await(hasText(pages.notices_missed(here, pages.notices_missedWhy["off"]!!)))
        node(tag("testNotices")).assertExists()
        val quiet = hasContentDescription(pages.offering_quiet) and isToggleable()
        reach(quiet)
        await(quiet and isOn())
        node(tag("changeQuiet")).performScrollTo()
        tap(tag("changeQuiet"))
        await(hasText(pages.offering_quietFrom))
        picture("avisos-horario")
        everythingIsNamed()
        reach(hasText(words.form_save))
        reach(quiet)
        await(quiet and isOff())
        reach(tag("chat-telegram"))
        await(hasText(pages.notices_shown))
        picture("avisos-telegram")
        everythingIsNamed()
        close()
        reach(tag("otherApp"))
        await(tag("setUpTell"))
        picture("avisos-outro-app")
        reach(tag("setUpTell"))
        await(tag("tellLink"))
        picture("avisos-outro-app-ligar")
        everythingIsNamed()
        reach(hasText(words.cancel))
        close()
        goBack()
    }

    /** What the bots write into pages and use without seeing: kept, shown and taken away again. */
    private fun keepingThings() {
        openSection("dados")
        reach(hasText(pages.sites_hiddenWords))
        node(hasSetTextAction() and hasContentDescription(pages.sites_wordToHide)).performTextInput("cascata")
        reach(tag("hideWord"))
        await(hasText(pages.sites_hiddenOne(1)))
        picture("dados-escondidas")
        everythingIsNamed()
        reach(hasText(pages.sites_unhide))
        awaitGone(hasText(pages.sites_hiddenOne(1)))
        close()
        reach(hasText(pages.sites_card))
        written(pages.sites_cardNumber, "4111111111111111")
        written(pages.sites_holder, "MARINA")
        written(pages.sites_expiry, "12/39")
        written(pages.sites_eachLimit, "50")
        picture("dados-cartao")
        everythingIsNamed()
        reach(hasText(pages.sites_keepIt))
        await(hasText(pages.sites_cardEnding("1111")))
        press(hasContentDescription(pages.sites_add))
        written(pages.sites_site, "exemplo.com")
        written(pages.sites_user, "marina")
        written(pages.sites_password, "uma-senha-longa")
        picture("dados-senha")
        everythingIsNamed()
        reach(hasText(pages.sites_keepIt))
        await(hasText("exemplo.com"))
        press(hasContentDescription(pages.vault_add))
        written(pages.form_name, "Chave de exemplo")
        written(pages.vault_value, "valor-1234")
        reach(hasText(pages.form_save))
        await(hasText("•••• 1234"))
        picture("dados")
        everythingIsNamed()
        largeAndBack("dados")
        reach(hasContentDescription(pages.sites_more("exemplo.com")))
        reach(hasText(pages.sites_forget))
        await(hasText(pages.sites_forgetTitle("exemplo.com")))
        picture("dados-esquecer")
        reach(hasText(pages.sites_forget) and hasClickAction())
        awaitGone(hasText("exemplo.com"))
        goBack()
    }

    /** Who entered, how many work at once and what is kept of each limit. */
    private fun keepingTheBotsGoing() {
        openSection("dispositivos")
        await(hasText(pages.record_kept))
        node(hasText(pages.record_kept)).performScrollTo()
        picture("registro")
        everythingIsNamed()
        goBack()
        openSection("bots")
        reach(tag("changeAtOnce"))
        reach(hasText("4") and hasClickAction())
        picture("ritmo-quantos")
        everythingIsNamed()
        reach(hasText(words.form_save))
        await(hasText(pages.general_botsAtOnce(4)))
        node(hasText(pages.general_nothingRunning)).performScrollTo()
        picture("ritmo")
        everythingIsNamed()
        largeAndBack("ritmo")
        goBack()
    }

    private fun written(
        field: String,
        text: String,
    ) = node(hasSetTextAction() and hasContentDescription(field)).performTextInput(text)

    private fun seeingToTheMachine() {
        openSection("servidor")
        reach(tag("renameServer"))
        node(tag("serverName")).performTextClearance()
        node(tag("serverName")).performTextInput("Casa")
        picture("servidor-nome")
        everythingIsNamed()
        reach(tag("saveServerName"))
        await(hasText("Casa") and hasAnyAncestor(tag("settings-servidor")))
        reach(tag("serverZone"))
        node(tag("zoneSearch")).performTextInput("Recife")
        await(tag("zone-America/Recife"))
        picture("servidor-fuso")
        everythingIsNamed()
        press(tag("zone-America/Recife"))
        await(hasText("America/Recife"))
        reach(tag("serverZone"))
        reach(hasText(pages.general_zoneAuto(""), substring = true))
        awaitGone(hasText("America/Recife"))
        reach(tag("serverSpace"))
        picture("servidor-armazenamento")
        everythingIsNamed()
        close()
        reach(tag("serverBackup"))
        await(tag("backUpNow"))
        picture("servidor-backup")
        everythingIsNamed()
        reach(tag("restoreBackup"))
        await(hasText(pages.copies_door) and hasAnyAncestor(isDialog()))
        picture("servidor-restaurar")
        device.pressBack()
        close()
        reach(tag("serverDiagnosis"))
        await(hasText(pages.care_fixing_again))
        picture("servidor-diagnostico")
        everythingIsNamed()
        close()
        reach(tag("serverRest"))
        await(tag("removeServer"))
        picture("servidor-pausar")
        everythingIsNamed()
        largeAndBack("servidor-pausar")
        reach(tag("careAlone"))
        await(hasText(pages.care_alone_note, substring = true))
        picture("servidor-sozinho")
        everythingIsNamed()
        close()
        reach(tag("serverRest"))
        reach(tag("oldChats"))
        await(hasText(pages.leaving_title, substring = true))
        picture("conversas-antigas")
        everythingIsNamed()
        close()
        goBack()
    }

    /** With two in the house, what is divided and what each role may do are on the page. */
    private fun dividingWithAnother() {
        invited("Marina", "member")
        // The two that start off: the shopping list and the calendar are divided from the start.
        val divided = listOf(pages.divides_bills_name, pages.divides_spending_name)
        val shown = { matcher: SemanticsMatcher ->
            waitOnScreen("never ${matcher.description}") {
                runCatching { compose.onNode(tag("peoplePage")).performScrollToNode(matcher) }.isSuccess
            }
        }
        // Two switches, the second while the first is still on its way: neither is lost.
        for (name in divided) {
            shown(hasText(name) and isToggleable())
            press(hasText(name) and isToggleable())
        }
        picture("pessoas-dividido")
        everythingIsNamed()
        shown(tag("rolesCard"))
        picture("pessoas-papeis")
        val roleOfMarina = hasContentDescription(pages.people_roleOf("Marina"), substring = true)
        shown(roleOfMarina)
        tap(roleOfMarina)
        await(isDialog())
        picture("pessoas-papel-folha")
        device.pressBack()
        largeAndBack("pessoas")
        goBack()
        node(tag("people")).performScrollTo()
        press(tag("people"))
        for (name in divided) {
            shown(hasText(name) and isToggleable())
            await(hasText(name) and isToggleable() and isOn())
        }
        goBack()
    }

    private fun changingABot() {
        tap(hasText(words.apps["conversas"]!!))
        tap(hasText("Nina"))
        await(tag("ask"))
        tap(hasText("Nina") and hasClickAction() and !held)
        await(tag("botForm"))
        picture("bot")
        everythingIsNamed()
        choosingWhatItDoesAlone()
        takingItElsewhere()
        picturingWhatTheAdvancedModeAdds()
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

    /** A draft that changes elsewhere while it is rewritten here asks which of the two stays. */
    private fun rewritingALetter() {
        fun server(name: String) =
            buildJsonObject {
                put("host", "127.0.0.1")
                put("port", argument(name).toInt())
            }
        val account =
            buildJsonObject {
                put("address", "ana@example.com")
                put("password", "senha-do-app")
                put("imap", server("imap"))
                put("smtp", server("smtp"))
            }
        val written = { text: String, id: String? ->
            PageCommands.putMailDraft(
                buildJsonObject {
                    id?.let { put("id", it) }
                    if (id == null) putJsonArray("to") { add("teo@example.com") }
                    if (id == null) put("subject", "Domingo")
                    put("text", text)
                },
            )
        }
        var id = ""
        elsewhere {
            tell(Command("addMailAccount", buildJsonObject { put("account", account) }))
            val made = tell(written("Oi, Théo! Vou sim.", null)).single()
            id =
                requireNotNull(made["mailDraft"])
                    .jsonObject
                    .getValue("id")
                    .jsonPrimitive.content
        }
        openApp("email")
        tap(hasText("Domingo", substring = true))
        node(tag("replyText")).performTextInput(" Levo a sobremesa.")
        elsewhere { tell(written("Oi, Théo! Chego ao meio-dia.", id)) }
        await(hasText(pages.mailPage_changedNote))
        picture("rascunho-conflito")
        everythingIsNamed()
        goBack()
        goBack()
        await(hasText(words.appsPage_work))
    }

    /** The model, the limit and the skills are offered only to who turned the advanced mode on. */
    private fun picturingWhatTheAdvancedModeAdds() {
        // The card of the skills shows only where the team has one.
        val skill =
            buildJsonObject {
                put("id", newId())
                put("name", "Planejar viagem")
                put("about", "Monta o roteiro dia a dia")
                put("text", "Pergunte as datas e monte o roteiro.")
                put("icon", "globe")
                put("color", "blue")
                put("version", 0)
                putJsonArray("agentIds") {}
            }
        advanced(true)
        elsewhere { tell(Command("putSkill", buildJsonObject { put("skill", skill) })) }
        for ((name, title) in listOf("bot-modelo-limite" to pages.form_limit, "bot-habilidades" to "Planejar viagem")) {
            node(hasText(title)).performScrollTo()
            picture(name)
        }
        advanced(false)
    }

    /** Two areas touched one right after the other are both kept, and are there on coming back. */
    private fun choosingWhatItDoesAlone() {
        val does = { area: String -> hasAnyAncestor(tag("trust-$area")) and hasText(pages.trust_levels_does) }
        reach(does("calendar"))
        reach(does("mail"))
        picture("bot-confianca")
        goBack()
        tap(hasText("Nina") and hasClickAction())
        for (area in listOf("calendar", "mail")) await(does(area) and isSelected())
        node(hasText(pages.form_unasked)).performScrollTo()
        picture("bot-rotinas")
        node(hasText(pages.deeds_title)).performScrollTo()
        picture("bot-feito")
    }

    /** A copy and a file of one, and one file of the whole team. */
    private fun takingItElsewhere() {
        tap(hasContentDescription(pages.teamCare_more))
        tap(hasText(pages.sharing_duplicate))
        await(hasText(pages.sharing_never))
        picture("bot-levar")
        everythingIsNamed()
        device.pressBack()
        tap(hasContentDescription(pages.teamCare_more))
        tap(hasText(pages.sharing_team))
        await(hasText(pages.sharing_teamNever))
        picture("bot-time")
        everythingIsNamed()
        reach(hasText(words.cancel))
    }

    /** Who was invited only to look is shown nothing of what they may not do. */
    private fun onlyLooking() {
        // The one who comes in last, while who takes care of the server is here to invite them.
        guest = invited("Paulo", "member")
        enterAs(invited("Carla", "viewer"))
        until("not in as one who only looks") { state?.watches == true }
        tap(hasContentDescription(words.settings))
        await(tag("section-dispositivos"))
        assertTrue(compose.onAllNodes(tag("people")).fetchSemanticsNodes().isEmpty())
        openSection("dispositivos")
        node(tag("leave")).performScrollTo()
        goBack()
        goBack()
        // The app of the bots is of the advanced mode: its page is reached from the conversation.
        tap(hasText(words.apps["conversas"]!!))
        tap(hasText("Nina"))
        tap(hasText("Nina") and hasClickAction())
        await(hasText(pages.deeds_title))
        val hidden = listOf(pages.trust_title, pages.botUse_title("Nina"), pages.form_newUnasked, pages.sharing_haveFile)
        for (title in hidden) assertTrue(title, compose.onAllNodes(hasText(title)).fetchSemanticsNodes().isEmpty())
        assertTrue(compose.onAllNodes(hasContentDescription(pages.teamCare_more)).fetchSemanticsNodes().isEmpty())
        picture("bot-so-ve")
        goBack()
        goBack()
        tap(hasText(words.apps["apps"]!!))
    }

    private fun leaving() {
        tap(hasContentDescription(words.settings))
        openSection("dispositivos")
        node(tag("leave")).performScrollTo()
        press(tag("leave"))
        node(tag("leaveNow")).performScrollTo()
        press(tag("leaveNow"))
        await(hasText(words.app_account_title))
    }

    /** A member who was invited: who takes care of the server has no such card. */
    private fun comingAsAGuestOfTheHouseAndErasingTheAccount() {
        enterAs(guest)
        tap(hasText(words.apps["apps"]!!))
        tap(hasContentDescription(words.settings))
        openSection("perfil")
        node(tag("eraseAccount")).performScrollTo()
        picture("apagar-conta")
        everythingIsNamed()
        press(tag("eraseAccount"))
        await(hasText(pages.account_sure))
        picture("apagar-conta-confirmar")
        tap(hasText(pages.account_erase) and hasAnyAncestor(isDialog()))
        await(hasText(words.app_account_title))
    }
}
