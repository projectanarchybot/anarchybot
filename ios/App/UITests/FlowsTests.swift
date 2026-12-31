// The flows of the app on a simulator, against the real server with the imitated engine, as those of the
// Android app. One server and one installation, so it is one walk in order. ANARCHY_PORT and ANARCHY_CODE say
// where the server is.
import AnarchyShared
import XCTest
import os

let patience: TimeInterval = 30
/// How long the sending of a touch takes when the machine of the tests holds it. It takes under half a second.
private let held: TimeInterval = 4
let wallPort: UInt16 = 4299
/// The language of the pictures of the web, beside which these are looked at.
private let portuguese = ["-AppleLanguages", "(pt-BR)", "-AppleLocale", "pt_BR"]

private struct DidNotEnter: Error {}

private final class Outcome<Value: Sendable>: Sendable {
    let value = OSAllocatedUnfairLock<Result<Value, any Error>?>(initialState: nil)
}

@MainActor
final class FlowsTests: XCTestCase {
    lazy var app = XCUIApplication()
    lazy var system = XCUIApplication(bundleIdentifier: "com.apple.springboard")
    let said = words(for: "pt")
    /// What has no name or is too small for a finger, on every screen of the walk.
    var nameless: [String] = []
    /// What was last touched, when the touch was held in the sending and what it brings is still to be seen.
    private var doubted: XCUIElement?

    func server() throws -> (port: UInt16, code: String) {
        let environment = ProcessInfo.processInfo.environment
        let port = try XCTUnwrap(environment["ANARCHY_PORT"].flatMap { UInt16($0) }, "give the port of the server")
        return (port, try XCTUnwrap(environment["ANARCHY_CODE"], "give the code"))
    }

    /// Not async: in an async test the first failure does not end it, and every touch after it goes nowhere.
    func testAWalkThroughTheApp() throws {
        continueAfterFailure = false
        let (port, code) = try server()
        let wall = try wallUp(to: port)
        startOutside()

        try comingIn(code)
        try makingABot()
        try talking()
        try stopping()
        try answering()
        try fallingAndComingBack(wall)
        turning()
        inTheDark()
        try largeLetters()
        try answeringFromANotice(port: port, code: code)
        leaving()
        XCTAssertEqual(nameless, [])
    }

    /// Runs after the walk, on the bot it made: how long the app takes to open, and what a long conversation
    /// takes to scroll.
    func testBMeasures() throws {
        continueAfterFailure = false
        let (port, code) = try server()
        let (other, talk) = try another(port: port, code: code)
        try finished(within: 6 * patience) {
            await other.open(talk)
            // Each is answered before the next: what waits for the bot goes to it together, in one request
            // that the imitated engine does not repeat back.
            for number in 1...15 {
                await other.send(talk, "echo \(number)\numa linha\noutra linha")
                try await Self.said("\(number)\n", in: talk, of: other)
            }
            await other.stop()
        }
        startOutside()
        enter(port, code)
        tap(tab("conversas"))
        tap(contact("Nina"))
        // Said in a conversation that is longer than the screen, with the keyboard over it.
        say("echo fim\numa linha\noutra linha")
        seen(app.staticTexts.matching(NSPredicate(format: "label BEGINSWITH 'fim'")).firstMatch)
        picture("conversa-comprida")
        let list = element("messages")
        let metrics: [any XCTMetric] = [
            XCTCPUMetric(application: app), XCTMemoryMetric(application: app),
            XCTOSSignpostMetric.scrollDecelerationMetric,
        ]
        measure(metrics: metrics) {
            list.swipeDown(velocity: .fast)
            list.swipeDown(velocity: .fast)
            list.swipeUp(velocity: .fast)
            list.swipeUp(velocity: .fast)
        }
    }

    /// Cold, with what was seen kept on the device.
    func testCOpening() throws {
        let (port, code) = try server()
        // Home asks nothing while there is no bot, which this makes where the walk did not get that far.
        let (other, _) = try another(port: port, code: code)
        try finished { await other.stop() }
        start()
        if atTheDoor() { enter(port, code) }
        seen(element("ask"))
        measure(metrics: [XCTApplicationLaunchMetric()]) {
            app.launch()
        }
    }

    func start(_ more: [String] = []) {
        app.launchArguments = portuguese + more
        app.launch()
    }

    // A failed test ends where it stood, with no `defer` run. What the next one needs is made sure of as it
    // begins, and what has to be let go of is let go of in a teardown.

    /// Whether the app opened at the screen that asks for a server, rather than in one, where the tabs are.
    func atTheDoor() -> Bool {
        let either = NSPredicate(format: "identifier == 'address' OR label == %@", said.apps["apps"] ?? "apps")
        return seen(app.descendants(matching: .any).matching(either).firstMatch).identifier == "address"
    }

    /// Launches at the screen that asks for a server, out of any the test before left the app in.
    func startOutside() {
        start()
        if !atTheDoor() { goingOut() }
    }

    /// Out of the server the app is in, to the screen that asks for another.
    func goingOut() {
        tap(tab("apps"))
        tap(button(said.settings))
        leaving()
    }

    /// Into the server of this machine at `port`, from the screen that asks for one.
    func enter(_ port: UInt16, _ code: String) {
        write("http://127.0.0.1:\(port)", in: "address")
        write(code, in: "code")
        tap(element("enter"))
    }

    func wallUp(to port: UInt16) throws -> Wall {
        let wall = Wall(port: wallPort, to: port)
        addTeardownBlock { wall.shut() }
        try wall.up()
        return wall
    }

    func element(_ identifier: String) -> XCUIElement {
        app.descendants(matching: .any).matching(identifier: identifier).firstMatch
    }

    func text(_ label: String) -> XCUIElement {
        app.staticTexts[label].firstMatch
    }

    @discardableResult
    func seen(_ element: XCUIElement, file: StaticString = #filePath, line: UInt = #line) -> XCUIElement {
        let came = brought { element.waitForExistence(timeout: patience) }
        XCTAssertTrue(came, "never \(element)", file: file, line: line)
        return element
    }

    func gone(_ element: XCUIElement, file: StaticString = #filePath, line: UInt = #line) {
        let left = brought { element.waitForNonExistence(timeout: patience) }
        XCTAssertTrue(left, "still \(element)", file: file, line: line)
    }

    func tap(_ element: XCUIElement, file: StaticString = #filePath, line: UInt = #line) {
        let found = seen(element, file: file, line: line)
        let sent = Date()
        found.tap()
        doubted = Date().timeIntervalSince(sent) < held ? nil : found
    }

    /// A machine with no processor to spare may hold a touch for five seconds in the sending, and the app never
    /// has it: the screen stays as it was. Only such a touch, after which nothing of what it brings came in the
    /// whole of the patience, is made once more, and said. One the app had and did nothing with is not.
    private func brought(_ wait: () -> Bool) -> Bool {
        let came = wait()
        let again = doubted
        doubted = nil
        guard !came, let again, again.exists, again.isHittable else { return came }
        XCTContext.runActivity(named: "Touched once more, the first was held in the sending: \(again)") { _ in }
        again.tap()
        return wait()
    }

    func button(_ label: String) -> XCUIElement {
        app.buttons[label].firstMatch
    }

    func tab(_ key: String) -> XCUIElement {
        button(said.apps[key] ?? key)
    }

    /// A line of the list of conversations, which is read together with what stands under the name.
    func contact(_ name: String) -> XCUIElement {
        app.buttons.matching(NSPredicate(format: "label BEGINSWITH %@", name)).firstMatch
    }

    func write(_ words: String, in identifier: String) {
        write(words, into: element(identifier))
    }

    func write(_ words: String, into field: XCUIElement) {
        tap(field)
        field.typeText(words)
    }

    func say(_ words: String) {
        write(words, in: "ask")
        // A slow simulator goes on writing after it says that it wrote.
        let whole = XCTNSPredicateExpectation(
            predicate: NSPredicate(format: "value == %@", words), object: element("ask"))
        wait(for: [whole], timeout: 3 * patience)
        tap(element("send"))
    }

    func back() {
        tap(button(said.back))
    }

    /// Beside which the picture of the web at the same width is looked at.
    func picture(_ name: String) {
        let taken = XCTAttachment(screenshot: app.screenshot())
        taken.name = name
        taken.lifetime = .keepAlways
        add(taken)
    }

    /// Whatever can be touched says what it is, and is large enough for a finger. What does not is kept for the end:
    /// a walk that ended at the first of them would tell nothing of the screens after it.
    ///
    /// Behind a sheet the page shows dimmed and is rightly hidden from who listens to the screen, which the audit
    /// takes for text with nothing to say it. There the page is audited on its own before, and what the sheet
    /// says is asked for piece by piece.
    func everythingIsNamed(on screen: String = #function, underASheet: Bool = false) throws {
        let keyboard = app.keyboards.firstMatch
        // The bar of suggestions stands on the keys, and it is of the system.
        let keys = keyboard.exists ? keyboard.frame.minY - 60 : .infinity
        let before = nameless.count
        try app.performAccessibilityAudit(
            for: [.sufficientElementDescription, .elementDetection, .trait, .hitRegion]
        ) { issue in
            let element = issue.element
            if underASheet && element == nil && issue.auditType == .elementDetection { return true }
            if let element, element.elementType == .other, element.frame.minY >= keys { return true }
            // An address is read as it is written.
            if element?.label == "http://127.0.0.1:\(wallPort)" { return true }
            let place = element.map { "\($0.elementType.rawValue) \"\($0.label)\" \($0.frame)" } ?? "?"
            self.nameless.append("\(screen): \(issue.compactDescription) \(place)")
            return true
        }
        // Said at once too: a walk that stops before its end would tell nothing of what was found.
        for found in nameless.dropFirst(before) { XCTContext.runActivity(named: found) { _ in } }
    }

    func comingIn(_ code: String) throws {
        seen(text(said.enter_title))
        picture("entrar")
        try everythingIsNamed()
        enter(wallPort, code)
        seen(text(said.app_noBots))
        picture("inicio-sem-bots")
    }

    private func makingABot() throws {
        tap(element("newBot"))
        write("Nina", in: "botName")
        write("Ajuda no dia a dia", in: "botDoes")
        tap(element("shape-arch"))
        tap(element("color-orange"))
        picture("novo-bot")
        try everythingIsNamed()
        tap(element("createBot"))
        seen(element("ask"))
    }

    private func talking() throws {
        say("echo bom dia")
        seen(text("bom dia"))
        picture("conversa")
        try everythingIsNamed()
        back()
        seen(element("ask"))
        XCTAssertFalse(app.keyboards.firstMatch.exists)
        picture("inicio")
        try everythingIsNamed()
        tap(tab("conversas"))
        seen(text(said.yourBots))
        picture("conversas")
        try everythingIsNamed()
        tap(tab("apps"))
        seen(text(said.appsPage_work))
        picture("apps")
        tap(button(said.settings))
        seen(element("leave"))
        picture("configuracoes")
        try everythingIsNamed()
        back()
        tap(tab("conversas"))
        tap(contact("Nina"))
        seen(text("bom dia"))
    }

    private func stopping() throws {
        say("slow")
        seen(element("stop"))
        picture("conversa-respondendo")
        tap(element("stop"))
        gone(element("stop"))
    }

    private func answering() throws {
        say("use bash make")
        // On the screen and not only in the list: it was once left above what is seen.
        let reachable = XCTNSPredicateExpectation(
            predicate: NSPredicate(format: "hittable == true"), object: seen(element("allow")))
        wait(for: [reachable], timeout: patience)
        picture("conversa-pedido")
        try everythingIsNamed()
        // The same request on the first screen and in the list of what waits.
        back()
        tap(tab("inicio"))
        seen(element("allow"))
        picture("inicio-pedido")
        tap(button(said.homePage_summary(0, 1)))
        seen(text(said.app_channelRequests))
        picture("pedidos")
        try everythingIsNamed()
        tap(element("allow"))
        gone(element("allow"))
        back()
        tap(tab("conversas"))
        tap(contact("Nina"))
        seen(app.staticTexts.matching(NSPredicate(format: "label CONTAINS 'yes'")).firstMatch)
    }

    private func fallingAndComingBack(_ wall: Wall) throws {
        wall.shut()
        seen(element("offline"))
        say("echo depois")
        seen(text(said.app_queued))
        picture("conversa-sem-rede")
        try wall.up()
        seen(text("depois"))
        gone(text(said.app_queued))
        // Said once, not twice.
        XCTAssertEqual(app.staticTexts.matching(NSPredicate(format: "label == 'echo depois'")).count, 1)
    }

    private func turning() {
        write("rascunho", in: "ask")
        addTeardownBlock { await MainActor.run { XCUIDevice.shared.orientation = .portrait } }
        for orientation in [UIDeviceOrientation.landscapeLeft, .portrait] {
            XCUIDevice.shared.orientation = orientation
            seen(element("ask"))
            XCTAssertEqual(element("ask").value as? String, "rascunho")
        }
    }

    /// The screens again in the dark theme. The app is asked for it as it opens: the simulator does not change its
    /// own from a test.
    private func inTheDark() {
        app.terminate()
        start(["-theme", "dark"])
        seen(element("ask"))
        picture("inicio-escuro")
        tap(tab("conversas"))
        seen(text(said.yourBots))
        picture("conversas-escuro")
        tap(contact("Nina"))
        seen(text("depois"))
        picture("conversa-escuro")
        back()
        tap(tab("apps"))
        seen(text(said.appsPage_work))
        picture("apps-escuro")
        tap(button(said.settings))
        seen(element("leave"))
        picture("configuracoes-escuro")
    }

    /// The largest letters the system has, those of who sees little.
    private func largeLetters() throws {
        app.terminate()
        start(["-UIPreferredContentSizeCategoryName", "UICTContentSizeCategoryAccessibilityXXXL"])
        seen(element("ask"))
        XCTAssertTrue(element("ask").isHittable)
        picture("inicio-letras-grandes")
        tap(tab("conversas"))
        picture("conversas-letras-grandes")
        tap(contact("Nina"))
        seen(element("send"))
        XCTAssertTrue(element("send").isHittable)
        picture("conversa-letras-grandes")
        app.terminate()
        start()
    }

    /// The app is left, another device of the person asks for something, and the notice is answered.
    private func answeringFromANotice(port: UInt16, code: String) throws {
        tap(tab("apps"))
        tap(button(said.settings))
        tap(app.switches[said.app_noticesTurnOn].firstMatch.switches.firstMatch)
        let allow = system.buttons["Allow"]
        if allow.waitForExistence(timeout: 10) { allow.tap() }

        let (other, talk) = try another(port: port, code: code)
        XCUIDevice.shared.press(.home)
        RunLoop.current.run(until: Date(timeIntervalSinceNow: 2))
        try finished { await other.send(talk, "use bash make") }

        // Of whatever kind the system draws its notices with, which changes from one version of it to the next.
        let ofNina = NSPredicate(format: "label CONTAINS 'Nina'")
        let notice = system.descendants(matching: .any).matching(ofNina).firstMatch
        seen(notice).press(forDuration: 1.2)
        tap(system.buttons[said.authorize].firstMatch)
        try finished {
            try await Self.answered(other)
            await other.stop()
        }
        app.activate()
    }

    /// Another device of the person, already in, and the conversation the walk began.
    func another(port: UInt16, code: String) throws -> (Session, String) {
        try finished {
            let door = Door(device: "anarchy-ios (iPhone; test)")
            guard case .good(let place) = address(of: "http://127.0.0.1:\(port)"),
                case .entered(let server) = await door.enter(place, code: code)
            else { throw DidNotEnter() }
            let other = await Session(door: door, server: server, store: Memory(), zone: "America/Sao_Paulo")
            await other.start()
            return (other, try await Self.firstConversation(of: other))
        }
    }

    /// Waits here for what another device does, without making the whole test async. The other device works away
    /// from the main thread, which stands still meanwhile.
    @discardableResult
    func finished<Value: Sendable>(
        within time: TimeInterval = patience, _ work: @escaping @Sendable () async throws -> Value
    ) throws -> Value {
        let outcome = Outcome<Value>()
        let done = expectation(description: "the other device")
        Task.detached {
            let result: Result<Value, any Error>
            do { result = .success(try await work()) } catch { result = .failure(error) }
            outcome.value.withLock { $0 = result }
            done.fulfill()
        }
        wait(for: [done], timeout: time)
        return try XCTUnwrap(outcome.value.withLock { $0 }).get()
    }

    /// The conversation of the walk, or one with a bot made now where the walk did not get that far.
    private nonisolated static func firstConversation(of session: Session) async throws -> String {
        var asked = false
        for await state in await session.states() where state.link == .online {
            guard let workspace = state.workspace else { continue }
            if let first = workspace.conversations.first { return first.id }
            if let bot = state.bots.first {
                let talk = newId()
                await session.create([bot.id], "echo bom dia", conversationId: talk)
                try await Self.said("bom dia", in: talk, of: session)
                return talk
            }
            if asked { continue }
            asked = true
            let refused = await session.addBot(
                name: "Nina", does: "Ajuda no dia a dia", shape: "arch", color: "orange")
            if refused != nil { break }
        }
        throw CancellationError()
    }

    private nonisolated static func said(_ start: String, in talk: String, of session: Session) async throws {
        for await state in await session.states() {
            let last = state.conversations[talk]?.messages.last
            if let last, last.agentId != nil, !last.open, last.text.hasPrefix(start) { return }
        }
        throw CancellationError()
    }

    private nonisolated static func answered(_ session: Session) async throws {
        for await state in await session.states() {
            if state.workspace?.requests.isEmpty == true { return }
        }
    }

    /// Out, from the settings.
    func leaving() {
        tap(element("leave"))
        tap(element("leaveNow"))
        seen(text(said.enter_title))
    }
}
