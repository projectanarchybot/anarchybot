// The store and the linking of services, with their pictures. It signs in to nothing outside: what leads to a
// provider is looked at up to the button.
import XCTest

extension FlowsTests {
    /// Runs after the others, which leave a bot on the server. It catches a store that does not open, a page of
    /// a service or a sheet that does not rise, and a button without a name.
    func testGTheStore() throws {
        continueAfterFailure = false
        let (port, code) = try server()
        try startIn(port, code)
        theStore("")
        inOtherLooks { theStore($0) }
        XCTAssertEqual(nameless, [])
    }

    private func theStore(_ look: String) {
        opening("prontos")
        seen(element("shopSearch"))
        seen(element("service:notion"))
        picture("loja-frente\(look)")
        XCTAssertNoThrow(try everythingIsNamed(on: "loja-frente"))

        tap(element("service:notion"))
        seen(element("serviceGo"))
        picture("loja-servico\(look)")
        XCTAssertNoThrow(try everythingIsNamed(on: "loja-servico", underASheet: true))
        tap(button(said.cancel))

        tap(element("chip:services"))
        seen(element("chip:linked"))
        picture("loja-servicos\(look)")
        XCTAssertNoThrow(try everythingIsNamed(on: "loja-servicos"))

        tap(element("chip:bots"))
        tap(beginning("put:"))
        seen(element("acceptBots"))
        picture("loja-bot\(look)")
        XCTAssertNoThrow(try everythingIsNamed(on: "loja-bot", underASheet: true))
        // Nothing is installed by looking.
        tap(button(said.cancel))

        tap(element("chip:skills"))
        tap(beginning("add:"))
        seen(element("skillPut"))
        picture("loja-habilidade\(look)")
        XCTAssertNoThrow(try everythingIsNamed(on: "loja-habilidade", underASheet: true))
        tap(button(said.cancel))

        tap(element("chip:routines"))
        picture("loja-rotinas\(look)")
        XCTAssertNoThrow(try everythingIsNamed(on: "loja-rotinas"))
        back()

        tap(element("arrangeApps"))
        seen(element("searchApps"))
        picture("loja-apps-organizar\(look)")
        XCTAssertNoThrow(try everythingIsNamed(on: "loja-apps"))
    }

    private func beginning(_ identifier: String) -> XCUIElement {
        app.descendants(matching: .any).matching(NSPredicate(format: "identifier BEGINSWITH %@", identifier)).firstMatch
    }
}
