import XCTest

// The pages of the apps and the call with a bot, with their pictures in the light, in the dark and with the
// largest letters. The agenda has a server of its own (ANARCHY_AGENDA_PORT and ANARCHY_AGENDA_CODE), where
// ANARCHY_CALENDAR, the calendar that only pretends, is linked; the rest is on the server of the walk.
@testable import AnarchyShared

extension FlowsTests {
    /// Runs after the others, which leave the app in.
    func testDThePagesAndTheCall() throws {
        continueAfterFailure = false
        let (port, code) = try server()
        let wall = Wall(port: wallPort, to: port)
        try wall.up()
        defer { wall.shut() }
        try turningTheVoiceOn(port: port, code: code)
        start()
        goingOut()
        try agenda()
        inOtherLooks { look in
            opening("agenda")
            seen(element("addEvent"))
            picture("agenda\(look)")
        }
        // In again through the wall, to take the network away from the pages.
        start()
        goingOut()
        enterThroughTheWall(code)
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

    /// Out of the server the app is in, to the screen that asks for another.
    private func goingOut() {
        tap(tab("apps"))
        tap(button(said.settings))
        tap(element("leave"))
        tap(element("leaveNow"))
        seen(text(said.enter_title))
    }

    private func turningTheVoiceOn(port: UInt16, code: String) throws {
        let (other, _) = try another(port: port, code: code)
        try finished {
            let install = Command(type: "voiceInstall", fields: ["english": .flag(false)])
            _ = await other.refusal(install)
            for await state in await other.states() where state.workspace?.calls == true { break }
            await other.stop()
        }
    }

    private func opening(_ key: String) {
        tap(tab("apps"))
        tap(button(said.apps[key] ?? key))
    }

    /// On a server of its own, which no address of the web reaches.
    private func agenda() throws {
        let environment = ProcessInfo.processInfo.environment
        let port = try XCTUnwrap(environment["ANARCHY_AGENDA_PORT"], "give the port of the server of the agenda")
        let code = try XCTUnwrap(environment["ANARCHY_AGENDA_CODE"], "give its code")
        let address = try XCTUnwrap(environment["ANARCHY_CALENDAR"], "give the calendar")
        write("http://127.0.0.1:\(port)", in: "address")
        write(code, in: "code")
        tap(element("enter"))
        opening("agenda")
        seen(element("calendarAddress"))
        picture("agenda-ligar")
        try everythingIsNamed()
        tap(button(said.linking_other))
        write(address, in: "calendarAddress")
        app.textFields[said.linking_user].firstMatch.tap()
        app.textFields[said.linking_user].firstMatch.typeText("ana")
        app.secureTextFields[said.linking_password].firstMatch.tap()
        app.secureTextFields[said.linking_password].firstMatch.typeText("senha-do-app")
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
        try everythingIsNamed()
        tap(button(said.close))
        back()
    }

    /// The system offers to keep a password just typed, some seconds after its field is gone, over whatever is
    /// on the screen by then. It is waited for, so that it does not take what is typed next.
    private func notSavingThePassword() {
        let notNow = app.buttons["Not Now"]
        if notNow.waitForExistence(timeout: 2 * patience) {
            notNow.tap()
            XCTAssertTrue(notNow.waitForNonExistence(timeout: patience))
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
        XCTAssertTrue(element("offline").waitForNonExistence(timeout: patience))
        seen(labelled("Ligar para a escola"))
        picture("quadro")
        try everythingIsNamed()
        tap(labelled("Regar as plantas"))
        seen(button(said.board_finish))
        picture("quadro-opcoes")
        try everythingIsNamed()
        tap(button(said.board_finish))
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
    private func call() {
        tap(element("call"))
        let allow = system.buttons["Allow"]
        let until = Date() + patience
        while !element("hangUp").exists && Date() < until {
            if allow.exists { allow.tap() }
        }
        seen(element("hangUp"))
    }

    private func hangUp() {
        tap(element("hangUp"))
        XCTAssertTrue(element("hangUp").waitForNonExistence(timeout: patience))
    }

    /// What `see` walks to, again in the dark and with the largest letters.
    private func inOtherLooks(_ see: (String) -> Void) {
        let largest = ["-UIPreferredContentSizeCategoryName", "UICTContentSizeCategoryAccessibilityXXXL"]
        for (look, arguments) in [("-escuro", ["-theme", "dark"]), ("-letras-grandes", largest)] {
            app.terminate()
            start(arguments)
            see(look)
        }
        app.terminate()
    }

    /// What is read together with what stands around it.
    private func labelled(_ words: String) -> XCUIElement {
        app.descendants(matching: .any).matching(NSPredicate(format: "label CONTAINS %@", words)).firstMatch
    }
}
