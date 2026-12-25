import XCTest

// The pages of the apps and the call with a bot, on the server and the bot of the walk, with their pictures
// in the light, in the dark and with the largest letters. ANARCHY_CALENDAR is where the calendar that only
// pretends is.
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
        // In again through the wall, to take the network away from the pages.
        tap(tab("apps"))
        tap(button(said.settings))
        tap(element("leave"))
        tap(element("leaveNow"))
        seen(text(said.enter_title))
        enterThroughTheWall(code)
        seen(element("ask"))

        try agenda()
        try board(wall)
        try calling()
        lookingAgain("-escuro", ["-theme", "dark"])
        lookingAgain(
            "-letras-grandes", ["-UIPreferredContentSizeCategoryName", "UICTContentSizeCategoryAccessibilityXXXL"])
        XCTAssertEqual(nameless, [])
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

    private func agenda() throws {
        let address = try XCTUnwrap(ProcessInfo.processInfo.environment["ANARCHY_CALENDAR"], "give the calendar")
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
        tap(element("addEvent"))
        write("Dentista", in: "eventName")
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

    /// Asks for the call, and lets the app use the microphone when it is the first time.
    private func call() {
        tap(element("call"))
        let allow = system.buttons["Allow"]
        if allow.waitForExistence(timeout: 5) { allow.tap() }
        seen(element("hangUp"))
    }

    private func hangUp() {
        tap(element("hangUp"))
        XCTAssertTrue(element("hangUp").waitForNonExistence(timeout: patience))
    }

    private func lookingAgain(_ look: String, _ arguments: [String]) {
        app.terminate()
        start(arguments)
        opening("agenda")
        seen(element("addEvent"))
        picture("agenda\(look)")
        back()
        tap(tab("quadro"))
        seen(element("addTask"))
        picture("quadro\(look)")
        tap(tab("conversas"))
        tap(contact("Nina"))
        call()
        picture("ligacao\(look)")
        hangUp()
        app.terminate()
    }

    /// What is read together with what stands around it.
    private func labelled(_ words: String) -> XCUIElement {
        app.descendants(matching: .any).matching(NSPredicate(format: "label CONTAINS %@", words)).firstMatch
    }
}
