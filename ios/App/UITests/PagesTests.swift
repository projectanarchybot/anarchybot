import XCTest

// The pages of the apps and the call with a bot, with their pictures in the light, in the dark and with the
// largest letters. The agenda and the mail have a server of their own (ANARCHY_AGENDA_PORT and
// ANARCHY_AGENDA_CODE), where those that only pretend are linked; the rest is on the server of the walk.
@testable import AnarchyShared

extension FlowsTests {
    /// Runs after the others, which leave the app in.
    func testDThePagesAndTheCall() throws {
        continueAfterFailure = false
        let (port, code) = try server()
        let wall = try wallUp(to: port)
        try turningTheVoiceOn(port: port, code: code)
        try agenda()
        inOtherLooks { look in
            opening("agenda")
            seen(element("addEvent"))
            picture("agenda\(look)")
            tap(button(said.agendaPage_views_month))
            seen(button(said.agendaPage_nextMonth))
            picture("agenda-mes\(look)")
        }
        // In again through the wall, to take the network away from the pages.
        try startIn(wallPort, code)
        seen(element("ask"))

        try board(wall)
        try calling()
        inOtherLooks { look in
            tap(tab("quadro"))
            seen(element("addTask"))
            picture("quadro\(look)")
            tap(tab("conversas"))
            tap(contact("Nina"))
            call()
            picture("ligacao\(look)")
            hangUp()
        }
        XCTAssertEqual(nameless, [])
    }

    /// Runs after the others too: each page opened from the apps, and the form of those that have one, which
    /// catches a page that does not open, falls on what the server tells or has a button without a name.
    func testEThePagesOfTheApps() throws {
        continueAfterFailure = false
        let (port, code) = try server()
        try startIn(port, code)
        everyPage("")
        inOtherLooks { everyPage($0) }
        XCTAssertEqual(nameless, [])
    }

    /// The pages of the bots, of the consumption, of the accounts and of the people, each reached by the way
    /// the person has.
    func testFThePagesOfTheTeam() throws {
        continueAfterFailure = false
        let (port, code) = try server()
        try startIn(port, code)
        theTeam("")
        inOtherLooks { theTeam($0) }
        XCTAssertEqual(nameless, [])
    }

    /// Looking after the server and the providers of AI, each thing on its card and what rises from it. Nothing
    /// is confirmed: the server of the walk goes on as it was.
    func testGTheServerAndTheAccounts() throws {
        continueAfterFailure = false
        let (port, code) = try server()
        try startIn(port, code)
        try lookingAfter("")
        try inOtherLooks { try lookingAfter($0) }
        XCTAssertEqual(nameless, [])
    }

    private func lookingAfter(_ look: String) throws {
        let pages = pageWords(for: "pt")
        tap(tab("apps"))
        tap(button(said.settings))
        tap(element("help"))
        seen(element("web-help"))
        picture("servidor-ajuda\(look)")
        try everythingIsNamed(on: "servidor-ajuda\(look)")
        back()

        tap(element("section-servidor"))
        seen(element("serverBackup"))
        picture("servidor-cartao\(look)")
        try everythingIsNamed(on: "servidor-cartao\(look)")
        // With the largest letters the last lines are below the screen.
        app.swipeUp()
        try rising("serverBackup", showing: element("copyNow"), "servidor-copia\(look)")
        try rising("repair", showing: button(pages.care_fixing_again), "servidor-reparo\(look)")
        tap(element("serverRest"))
        tap(element("happened"))
        seen(element("closeHappened"))
        picture("servidor-historico\(look)")
        try everythingIsNamed(on: "servidor-historico\(look)", underASheet: true)
        tap(element("closeHappened"))
        gone(element("closeHappened"))
        try rising("removeServer", showing: element("removeName"), "servidor-remover\(look)", leave: said.cancel)
        tap(button(said.close))
        back()

        tap(element("section-provedores"))
        seen(element("accounts"))
        picture("contas-cartao\(look)")
        try everythingIsNamed(on: "contas-cartao\(look)")
        try rising("changeLimit", showing: element("monthLimit"), "contas-limite\(look)", leave: said.cancel)
        back()

        tap(element("section-dispositivos"))
        seen(element("endLink"))
        picture("servidor-aparelhos\(look)")
        try rising("endLink", showing: element("confirm"), "servidor-encerrar-link\(look)", leave: said.cancel)
    }

    /// Opens what the button of `identifier` raises, looks at it and leaves it as it was.
    private func rising(
        _ identifier: String, showing shown: XCUIElement, _ name: String, leave: String? = nil
    ) throws {
        tap(element(identifier))
        seen(shown)
        picture(name)
        try everythingIsNamed(on: name, underASheet: true)
        tap(button(leave ?? said.close))
        gone(shown)
    }

    private func theTeam(_ look: String) {
        opening("agentes")
        seen(element("addBot"))
        picture("agentes\(look)")
        XCTAssertNoThrow(try everythingIsNamed(on: "agentes"))
        tap(contact("Nina"))
        seen(element("saveForm"))
        picture("agente\(look)")
        XCTAssertNoThrow(try everythingIsNamed(on: "agente"))
        back()
        back()
        opening("uso")
        seen(element("limits"))
        picture("uso\(look)")
        XCTAssertNoThrow(try everythingIsNamed(on: "uso"))
        tap(element("limits"))
        seen(element("refreshLimits"))
        picture("limites\(look)")
        XCTAssertNoThrow(try everythingIsNamed(on: "limites"))
        back()
        back()
        tap(tab("apps"))
        tap(button(said.settings))
        tap(element("section-pessoas"))
        seen(element("inviteName"))
        picture("pessoas\(look)")
        XCTAssertNoThrow(try everythingIsNamed(on: "pessoas"))
        back()
        back()
    }

    /// The account of the mail that only pretends, one message answered.
    func testFTheMailIsLinkedAndAnswered() throws {
        continueAfterFailure = false
        try startAtHome(withABot: true)
        let pages = pageWords(for: "pt")
        opening("email")
        write("ana@example.com", into: element("mailAddress"))
        write("senha-do-app", into: app.secureTextFields[pages.linking_password].firstMatch)
        tap(button(pages.linking_link))
        // What can be done with it is offered, and left for later here.
        seen(element("offers"))
        notSavingThePassword()
        picture("loja-oferta-email")
        try everythingIsNamed()
        tap(button(pages.linking_offers_later))
        seen(element("writeMail"))
        seen(labelled("Domingo"))
        picture("email")
        try everythingIsNamed()
        tap(labelled("Domingo"))
        tap(element("replyMail"))
        seen(element("replyText"))
        write("Vou sim.", into: element("replyText"))
        picture("email-resposta")
        try everythingIsNamed()
        tap(element("sendMail"))
        // It went: the list is on again.
        seen(element("writeMail"))
        picture("email-enviado")
        tap(element("writeMail"))
        seen(element("mailTo"))
        picture("email-escrever")
    }

    /// A quick note due today, which the first screen then tells, and the event of a notice of the phone:
    /// it catches a note that is not kept, a day left off the home and an event with no words.
    func testGTheNoteTheDayAndTheNoticeEvent() throws {
        continueAfterFailure = false
        let (port, code) = try server()
        try startIn(port, code)
        opening("listas")
        tap(element("note"))
        write("pagar o aluguel hoje", in: "noteText")
        picture("rotinas-sobras-anotar")
        try everythingIsNamed(on: "anotar", underASheet: true)
        tap(element("saveNote"))
        back()
        noticeAndDay("")
        inOtherLooks { noticeAndDay($0) }
        XCTAssertEqual(nameless, [])
    }

    private func noticeAndDay(_ look: String) {
        let pages = pageWords(for: "pt")
        tap(tab("inicio"))
        seen(labelled("Pagar o aluguel"))
        picture("rotinas-sobras-hoje\(look)")
        XCTAssertNoThrow(try everythingIsNamed(on: "hoje"))
        opening("automacoes")
        tap(element("addAutomation"))
        let event = NSPredicate(format: "label BEGINSWITH %@", "\(pages.automations_event):")
        tap(app.buttons.matching(event).firstMatch)
        tap(button(pages.automations_events_notice_arrived_word))
        seen(text(pages.automations_fields_app_lead))
        picture("automacoes-aviso-do-celular\(look)")
        XCTAssertNoThrow(try everythingIsNamed(on: "automacoes-aviso"))
        back()
        back()
    }

    private func everyPage(_ look: String) {
        // The page, what says that it is drawn and, of those with a form, a field of the form its button opens.
        let pages = [
            ("rotinas", "addRoutine", "routineTask"), ("automacoes", "addAutomation", "stepTask"),
            ("fluxos", "addFlow", "stepTask"), ("listas", "createList", ""), ("dinheiro", "addMoney", ""),
            ("saude", "addHealth", ""), ("sobre", "searchAbout", ""), ("arquivos", "newFolder", ""),
            ("email", "mailAddress", ""),
        ]
        for (key, ready, form) in pages {
            opening(key)
            seen(element(ready))
            picture("\(key)\(look)")
            XCTAssertNoThrow(try everythingIsNamed(on: key))
            if !form.isEmpty {
                tap(element(ready))
                seen(element(form))
                picture("\(key)-nova\(look)")
                XCTAssertNoThrow(try everythingIsNamed(on: "\(key)-nova"))
                back()
            }
            back()
        }
    }

    func turningTheVoiceOn(port: UInt16, code: String) throws {
        let (other, _) = try another(port: port, code: code)
        try finished {
            let install = Command(type: "voiceInstall", fields: ["english": .flag(false)])
            _ = await other.refusal(install)
            for await state in await other.states() where state.workspace?.calls == true { break }
            await other.stop()
        }
    }

    func opening(_ key: String) {
        tap(tab("apps"))
        seen(button(said.settings))
        // With the largest letters the last apps are below the screen, and are not there until they come near it.
        let wanted = button(said.apps[key] ?? key)
        for _ in 0..<6 where !wanted.exists { app.swipeUp() }
        tap(wanted)
    }

    /// In the server of its own that no address of the web reaches: only such a one links what is in this machine.
    /// What is made for a linked account is offered only where a bot would do it.
    private func startAtHome(withABot: Bool = false) throws {
        let environment = ProcessInfo.processInfo.environment
        let port = try XCTUnwrap(
            environment["ANARCHY_AGENDA_PORT"].flatMap { UInt16($0) }, "give the port of the server of the agenda")
        let code = try XCTUnwrap(environment["ANARCHY_AGENDA_CODE"], "give its code")
        if withABot {
            let (other, _) = try another(port: port, code: code)
            try finished { await other.stop() }
        }
        try startIn(port, code)
    }

    private func agenda() throws {
        try startAtHome()
        opening("agenda")
        seen(element("calendarUser"))
        XCTAssertFalse(element("calendarAddress").exists, "no address is asked of anybody")
        picture("agenda-ligar")
        try everythingIsNamed()
        write("ana", into: app.textFields[said.linking_user].firstMatch)
        write("senha-do-app", into: app.secureTextFields[said.linking_password].firstMatch)
        tap(button(said.linking_link))
        seen(element("addEvent"))
        notSavingThePassword()
        tap(element("addEvent"))
        write("Dentista", in: "eventName")
        // With the keys up: what saves has to be reached all the same.
        picture("agenda-escrevendo")
        tap(element("saveEvent"))
        seen(labelled("Dentista"))
        picture("agenda")
        try everythingIsNamed()
        tap(labelled("Dentista"))
        picture("agenda-compromisso")
        seen(text(said.agendaPage_calendarNamed("Pessoal")))
        seen(button(said.agendaPage_change))
        seen(button(said.agendaPage_takeOut))
        try everythingIsNamed(underASheet: true)
        tap(button(said.close))
        back()
    }

    /// The system offers to keep a password just typed, some seconds after its field is gone, over whatever is
    /// on the screen by then. It is waited for, so that it does not take what is typed next.
    func notSavingThePassword(within wait: TimeInterval = 2 * patience) {
        let notNow = app.buttons["Not Now"]
        if notNow.waitForExistence(timeout: wait) {
            tap(notNow)
            gone(notNow)
        }
    }

    private func board(_ wall: Wall) throws {
        tap(tab("quadro"))
        seen(element("addTask"))
        picture("quadro-vazio")
        try everythingIsNamed()
        wall.shut()
        seen(element("offline"))
        for name in ["Regar as plantas", "Ligar para a escola"] {
            tap(element("addTask"))
            write(name, in: "taskName")
            tap(element("saveTask"))
            seen(labelled(name))
        }
        picture("quadro-sem-rede")
        try wall.up()
        gone(element("offline"))
        seen(labelled("Ligar para a escola"))
        picture("quadro")
        try everythingIsNamed()
        tap(labelled("Regar as plantas"))
        seen(button(said.board_finish))
        picture("quadro-opcoes")
        seen(text("Regar as plantas"))
        try everythingIsNamed(underASheet: true)
        tap(button(said.board_finish))
        gone(button(said.board_finish))
        tap(element("column-done"))
        seen(labelled("Regar as plantas"))
        picture("quadro-feitas")
    }

    private func calling() throws {
        tap(tab("conversas"))
        tap(contact("Nina"))
        call()
        picture("ligacao")
        try everythingIsNamed()
        tap(element("mute"))
        picture("ligacao-silenciada")
        tap(element("mute"))
        tap(element("minimizeCall"))
        seen(element("callBar"))
        picture("ligacao-minimizada")
        tap(element("backToCall"))
        hangUp()
        back()
    }

    /// Asks for the call, and lets the app use the microphone when it is the first time, which a slow machine
    /// may take long to ask.
    func call() {
        tap(element("call"))
        let allow = system.buttons["Allow"]
        let until = Date() + patience
        while !element("hangUp").exists && Date() < until {
            if allow.exists { allow.tap() }
        }
        seen(element("hangUp"))
    }

    func hangUp() {
        tap(element("hangUp"))
        gone(element("hangUp"))
    }

    /// What `see` walks to, again in the dark and with the largest letters.
    func inOtherLooks(_ see: (String) throws -> Void) rethrows {
        for (look, arguments) in otherLooks {
            app.terminate()
            start(arguments)
            try see(look)
        }
        app.terminate()
    }

    /// What is read together with what stands around it.
    private func labelled(_ words: String) -> XCUIElement {
        app.descendants(matching: .any).matching(NSPredicate(format: "label CONTAINS %@", words)).firstMatch
    }
}
