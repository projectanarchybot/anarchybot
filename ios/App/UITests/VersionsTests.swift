// Reporting an answer from its conversation, and the screens shown in the store: each language has a server
// of its own (ANARCHY_STORE_PT_PORT and _CODE, ANARCHY_STORE_EN_PORT and _CODE), so that what is written is of
// that language. Only the workflow of TestFlight starts those two.
import XCTest

@testable import AnarchyShared

/// What one language writes on the screens of the store, as StoreTest.kt of Android.
private struct Shown {
    let language: String
    let roles: [String]
    let asked: String
    let answered: String
}

private let shown = [
    Shown(
        language: "pt", roles: ["Ajuda no dia a dia", "Cuida das contas", "Planeja a semana"],
        asked: "Como está a minha semana?", answered: "Sua semana está tranquila"),
    Shown(
        language: "en", roles: ["Helps day to day", "Keeps the bills", "Plans the week"],
        asked: "How is my week looking?", answered: "Your week is calm"),
]

extension FlowsTests {
    func testEReportingAnAnswer() throws {
        continueAfterFailure = false
        let (port, code) = try server()
        // A bot and an answer of its own where the walk did not get that far.
        let (other, _) = try another(port: port, code: code)
        try finished { await other.stop() }
        try startIn(port, code)
        tap(tab("conversas"))
        tap(contact("Nina"))
        let heads = app.descendants(matching: .any).matching(identifier: "answerHead")
        seen(heads.firstMatch)
        heads.element(boundBy: heads.count - 1).press(forDuration: 1.2)
        let pages = pageWords(for: "pt")
        tap(button(pages.report_menu))
        seen(element("reportSend"))
        picture("denuncia")
        try everythingIsNamed(underASheet: true)
        tap(element("reportSend"))
        seen(text(pages.report_sent))
        picture("denuncia-enviada")
        tap(button(said.close))
    }

    func testFStorePictures() throws {
        let environment = ProcessInfo.processInfo.environment
        guard environment["ANARCHY_STORE_PT_PORT"] != nil else {
            throw XCTSkip("the servers of the pictures of the store are started by the workflow of TestFlight")
        }
        continueAfterFailure = false
        for one in shown {
            let key = "ANARCHY_STORE_\(one.language.uppercased())"
            let port = try XCTUnwrap(environment["\(key)_PORT"].flatMap { UInt16($0) }, "no \(key)_PORT")
            let code = try XCTUnwrap(environment["\(key)_CODE"], "no \(key)_CODE")
            try storePictures(one, port: port, code: code)
        }
    }

    private func storePictures(_ one: Shown, port: UInt16, code: String) throws {
        let given = try cookie(port, code)
        let origin = "http://127.0.0.1:\(port)"
        try finished {
            let door = Door(device: "anarchy-ios (iPhone; test)")
            let other = await Session(
                door: door, server: Server(origin: origin, cookie: given), store: Memory(),
                zone: "America/Sao_Paulo")
            await other.start()
            let bots = [("Nina", "arch", "orange"), ("Tobias", "leaf", "blue"), ("Lia", "clover", "green")]
            for ((name, shape, color), role) in zip(bots, one.roles) {
                _ = await other.addBot(name: name, does: role, shape: shape, color: color)
            }
            await other.stop()
        }
        start(["-handedOrigin", origin, "-handedCookie", given, "-language", one.language, "-theme", "light"])
        let its = words(for: one.language)
        func place(_ key: String) { tap(button(its.apps[key] ?? key)) }
        place("conversas")
        tap(contact("Nina"))
        say(one.asked)
        seen(app.staticTexts.matching(NSPredicate(format: "label CONTAINS %@", one.answered)).firstMatch)
        picture("loja-\(one.language)-1-conversa")
        tap(button(its.back))
        place("inicio")
        seen(element("ask"))
        picture("loja-\(one.language)-2-inicio")
        place("conversas")
        seen(text(its.apps["agentes"] ?? ""))
        picture("loja-\(one.language)-3-bots")
        place("apps")
        seen(text(its.appsPage_work))
        picture("loja-\(one.language)-4-apps")
    }
}
