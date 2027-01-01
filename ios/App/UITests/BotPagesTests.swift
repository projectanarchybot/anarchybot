import XCTest

// The page of a bot and what the page of people has for the house, with their pictures. What a person does there
// is checked by name: a piece that did not come, or that says nothing to who does not see, ends the walk.
@testable import AnarchyShared

extension FlowsTests {
    /// Runs after the others, which leave the app in, and before the mail.
    func testFTheBotAndTheHouse() throws {
        continueAfterFailure = false
        let (port, code) = try server()
        try startIn(port, code)
        theBot("")
        inOtherLooks { theBot($0) }
        XCTAssertEqual(nameless, [])
    }

    private func theBot(_ look: String) {
        let pages = pageWords(for: "pt")
        // The name of the conversation opens the page of its bot.
        tap(tab("conversas"))
        tap(contact("Nina"))
        tap(element("headerOpens"))
        seen(element("saveForm"))
        seen(element("trust-mail"))
        picture("bot-perfil\(look)")
        XCTAssertNoThrow(try everythingIsNamed(on: "bot-perfil"))
        app.swipeUp()
        picture("bot-confianca\(look)")
        app.swipeUp()
        seen(element("deedsFilter"))
        picture("bot-feito\(look)")
        XCTAssertNoThrow(try everythingIsNamed(on: "bot-feito"))
        back()
        back()
        tap(tab("apps"))
        tap(button(said.settings))
        tap(element("section-pessoas"))
        tap(element("page-pessoas"))
        seen(element("inviteName"))
        app.swipeUp()
        tap(button(pages.namedRoles_add))
        seen(element("roleName"))
        picture("pessoas-papel-novo\(look)")
        XCTAssertNoThrow(try everythingIsNamed(on: "pessoas-papel-novo", underASheet: true))
        // A sheet of choices is left by dragging it down.
        app.swipeDown(velocity: .fast)
        gone(element("roleName"))
        picture("pessoas-papeis\(look)")
        back()
        back()
        back()
        opening("agentes")
        tap(contact("Nina"))
        tap(element("botCare"))
        tap(button(pages.sharing_download))
        seen(button(pages.sharing_duplicate))
        picture("bot-copia\(look)")
        XCTAssertNoThrow(try everythingIsNamed(on: "bot-copia", underASheet: true))
    }
}
