// The client of the app against the real server with the imitated engine, as the End to end workflow has
// it. ANARCHY_ORIGIN and ANARCHY_CODE say where it is.
import Foundation
import Testing

@testable import AnarchyShared

#if canImport(FoundationNetworking)
    import FoundationNetworking
#endif

private let patience = Duration.seconds(30)

private struct Unmet: Error {
    let what: String
}

/// The first state that holds what is waited for.
private func until(
    _ session: Session, _ what: String, _ holds: @escaping @Sendable (TeamState) -> Bool
) async throws -> TeamState {
    let states = await session.states()
    return try await withThrowingTaskGroup(of: TeamState.self) { group in
        group.addTask {
            for await state in states where holds(state) { return state }
            throw Unmet(what: what)
        }
        group.addTask {
            try await Task.sleep(for: patience)
            let last = await session.state
            throw Unmet(what: "\(what); last: \(last)")
        }
        defer { group.cancelAll() }
        return try #require(await group.next())
    }
}

extension TeamState {
    fileprivate func answer(_ id: String) -> String? {
        conversations[id]?.messages.last { $0.agentId != nil && !$0.open }?.text.trimmingCharacters(
            in: .whitespacesAndNewlines)
    }
}

private let door = Door(device: "anarchy-ios (iPhone; test)")

/// Where the server is, and the code to come in with.
private func given() throws -> (origin: String, code: String) {
    let environment = ProcessInfo.processInfo.environment
    let origin = try #require(environment["ANARCHY_ORIGIN"], "set ANARCHY_ORIGIN")
    let code = try #require(environment["ANARCHY_CODE"], "set ANARCHY_CODE")
    return (origin, code)
}

private func owner() async throws -> Server {
    let (origin, code) = try given()
    let entry = try await knocked(origin, ["code": .text(code)])
    let cookie = try #require(entry.cookie, "coming in: \(entry.status)")
    return Server(origin: origin, cookie: cookie)
}

private func joined(_ server: Server) async throws -> Session {
    let session = await Session(door: door, server: server, store: Memory(), zone: "America/Sao_Paulo")
    await session.start()
    _ = try await until(session, "online") { $0.link == .online && $0.workspace != nil }
    return session
}

@Test func theAppTalksWithTheRealServer() async throws {
    let (origin, code) = try given()
    let wrong = try await knocked(origin, ["code": .text(code == "000000" ? "000001" : "000000")])
    #expect(wrong.status == 401)
    let session = try await joined(owner())

    #expect(await session.addBot(name: "Nina", does: "Ajuda no dia", shape: "arch", color: "orange") == nil)
    let withBot = try await until(session, "with a bot") { $0.bots.contains { $0.name == "Nina" } }
    let bot = try #require(withBot.bots.first)

    let talk = newId()
    await session.create([bot.id], "echo bom dia", conversationId: talk)
    _ = try await until(session, "answered") { $0.answer(talk) == "bom dia" }

    await session.send(talk, "use bash make")
    let asked = try await until(session, "asked") { $0.workspace?.requests.isEmpty == false }
    let request = try #require(asked.workspace?.requests.first)
    #expect(await session.answer(request.approval.id, "once") == nil)
    _ = try await until(session, "allowed") { $0.answer(talk) == "yes" && $0.workspace?.requests.isEmpty == true }

    await session.send(talk, "slow")
    _ = try await until(session, "answering") { $0.conversations[talk]?.messages.last?.text.hasPrefix("..") == true }
    await session.stopAnswer(talk, agentId: bot.id)
    _ = try await until(session, "stopped") { $0.conversations[talk]?.messages.last?.open == false }

    // Falling and coming back loses and repeats nothing; what was written meanwhile goes once.
    await session.stop()
    await session.send(talk, "echo depois")
    await session.start()
    let back = try await until(session, "back") { $0.answer(talk) == "depois" && $0.queued.isEmpty }
    let said = back.conversations[talk]?.messages.filter { $0.agentId == nil }.map(\.text)
    #expect(said == ["echo bom dia", "use bash make", "slow", "echo depois"])

    let note = FileManager.default.temporaryDirectory.appendingPathComponent("\(newId()).txt")
    try Data("uma nota".utf8).write(to: note)
    defer { try? FileManager.default.removeItem(at: note) }
    await session.attach(talk, [(name: "nota.txt", file: note)])
    // The server may tell of the file before it answers who sent it.
    _ = try await until(session, "attached") {
        $0.conversations[talk]?.attachments.contains { $0.name == "nota.txt" } == true && $0.sending.isEmpty
    }
    await session.stop()
}

@Test func whoOnlyReadsIsToldNoAndTheAppKnowsIt() async throws {
    let owning = try await joined(owner())
    // The app invites nobody: the invitation is made as the web makes it.
    let invite = Command(type: "invite", fields: ["label": .text("Bia"), "role": .text("viewer")])
    let link = try #require(await owning.ask(invite).read(String.self, at: "link"))
    let token = try #require(link.components(separatedBy: "#invite=").last)
    let origin = try given().origin

    let entry = try await knocked(origin, ["invite": .text(token), "name": "Bia"])
    let cookie = try #require(entry.cookie, "invited: \(entry.status)")

    let reading = try await joined(Server(origin: origin, cookie: cookie))
    _ = try await until(reading, "known as one who reads") { $0.watches }
    #expect(await reading.addBot(name: "Outro", does: "Ajuda", shape: "arch", color: "orange") == "role")

    await reading.stop()
    await owning.stop()
}

@Test func whatIsWrittenOnAPageWithoutNetworkGoesOnceAndNoneIsLost() async throws {
    let session = try await joined(owner())
    let (bread, call) = (newId(), newId())
    for (id, title) in [(bread, "Comprar pão"), (call, "Ligar para a Bia")] {
        await session.write(.saveItem(["id": .text(id), "kind": "task", "title": .text(title), "version": .number(0)]))
    }
    let ours = [bread, call]
    let stands = { @Sendable (state: TeamState, stage: String) in
        state.things([Questions.cards("todo"), Questions.cards("done")])
            .filter { ours.contains($0.id) && $0.stage == stage }.count
    }
    _ = try await until(session, "written") { $0.writes.allSatisfy(\.taken) }
    await session.read(Questions.cards("todo"))
    _ = try await until(session, "read") { stands($0, "todo") == 2 && $0.writes.isEmpty }

    // Without network, the second mark does not take the place of the first.
    await session.stop()
    await session.write(.finishItem(bread, done: true))
    await session.write(.finishItem(call, done: true))
    #expect(stands(await session.state, "done") == 2)
    await session.start()
    _ = try await until(session, "taken") { $0.writes.allSatisfy(\.taken) }
    await session.read(Questions.cards("todo"))
    await session.read(Questions.cards("done"))
    _ = try await until(session, "kept by the server") { $0.writes.isEmpty && stands($0, "done") == 2 }

    // What the server does not take is said, and leaves the screen.
    await session.write(.saveItem(["id": .text(bread), "title": "Outro", "version": .number(99)]))
    _ = try await until(session, "refused") { $0.denied != nil && $0.writes.isEmpty }
    await session.stop()
}

/// What a call gave the speaker and what happened to it, kept for the test to look at.
private final class Heard: Sounding, @unchecked Sendable {
    private let lock = NSLock()
    private var sounds = 0
    private var events: [CallEvent] = []

    func mark(_: Int) {}
    func hush() {}

    func play(_: Data) {
        lock.withLock { sounds += 1 }
    }

    func add(_ event: CallEvent) {
        lock.withLock { events.append(event) }
    }

    var played: Bool { lock.withLock { sounds > 0 } }

    func any(_ holds: (CallEvent) -> Bool) -> Bool {
        lock.withLock { events.contains(where: holds) }
    }

    func news(_ kind: String) -> CallNews? {
        lock.withLock {
            events.reversed().lazy.compactMap { event -> CallNews? in
                if case .news(let news) = event, news.news == kind { news } else { nil }
            }.first
        }
    }
}

private func waited(_ what: String, _ holds: () -> Bool) async throws {
    let end = ContinuousClock.now + patience
    while !holds() {
        guard ContinuousClock.now < end else { throw Unmet(what: what) }
        try await Task.sleep(for: .milliseconds(50))
    }
}

/// 50 ms of a square wave, loud enough for the imitated voice to take it for speech.
private let loud = Data(
    (0..<heardPiece / 2).flatMap { at in
        withUnsafeBytes(of: Int16(at / 20 % 2 == 0 ? 8000 : -8000).littleEndian, Array.init)
    })

@Test func aCallWithABotIsHeardAnsweredAndHungUp() async throws {
    let session = try await joined(owner())
    let install = Command(type: "voiceInstall", fields: ["english": .flag(false)])
    #expect(await session.refusal(install) == nil)
    _ = try await until(session, "with calls") { $0.workspace?.calls == true }
    #expect(await session.addBot(name: "Tobias", does: "Atende", shape: "arch", color: "orange") == nil)
    let had = try await until(session, "with Tobias") { $0.bots.contains { $0.name == "Tobias" } }
    let bot = try #require(had.bots.first { $0.name == "Tobias" })
    let talk = newId()
    await session.create([bot.id], "echo oi", conversationId: talk)
    _ = try await until(session, "answered") { $0.answer(talk) == "oi" }

    let heard = Heard()
    let line = await CallLine(session, speaker: heard)
    let following = Task {
        for await event in line.events { heard.add(event) }
    }
    await line.begin(.callStart(talk, language: "pt"))
    try await waited("made") { heard.any { $0 == .made } }
    _ = try await until(session, "on a call") { $0.phone.ongoing?.conversationId == talk }
    try await waited("listening") { heard.news("state")?.state == "listening" }

    for piece in Array(repeating: loud, count: 12) + Array(repeating: Data(count: heardPiece), count: 20) {
        await line.heard(piece)
        try await Task.sleep(for: .milliseconds(50))
    }
    try await waited("understood") { heard.news("heard")?.text.contains("conta de luz") == true }
    try await waited("spoken to") { heard.news("sentence") != nil && heard.played }

    await line.leave()
    _ = try await until(session, "hung up") { $0.phone.ongoing == nil }
    await following.value
}

/// A session of the owner that says it speaks these numbers.
private func speaking(_ numbers: Numbers) async throws -> Session {
    let session = await Session(
        door: door, server: try await owner(), store: Memory(), zone: "America/Sao_Paulo", numbers: numbers)
    await session.start()
    return session
}

// The two whole screens are only for those that do not understand each other, and neither signs anybody out.
@Test func aServerOlderThanTheAppNeedsAndAnAppOlderThanItTakesAreToldApart() async throws {
    let ahead = try await speaking(Numbers(speaks: Contract.speaks + 9, least: Contract.speaks + 9))
    let behind = try await speaking(Numbers(speaks: 0, least: 0))

    _ = try await until(ahead, "a server too old") {
        if case .serverTooOld = $0.link { true } else { false }
    }
    _ = try await until(behind, "an app too old") { $0.link == .appTooOld }
    // Nothing of the server was taken from either.
    #expect(await ahead.state.workspace == nil)
    // Who looks after the server asks it to update from the app it refuses: taken, or not now.
    let asked = await ahead.askUpdate()
    #expect(asked == 202 || asked == 409)
    await ahead.stop()
    await behind.stop()
}

/// What was shared goes whole, once, whether to a bot or to the files.
@Test func whatWasSharedGoesOnceToABotAndToTheFiles() async throws {
    let session = try await joined(owner())
    let state = try await until(session, "with a bot") { _ in true }
    // Another test of the same server may make hers meanwhile, and then this one is refused: any bot serves.
    if state.bots.isEmpty {
        _ = await session.addBot(name: "Nina", does: "Ajuda no dia", shape: "arch", color: "orange")
    }
    let bot = try #require(try await until(session, "bot") { !$0.bots.isEmpty }.bots.first)
    let folder = FileManager.default.temporaryDirectory.appending(path: newId())
    defer { try? FileManager.default.removeItem(at: folder) }
    let shelf = Shelf(folder: folder)
    let words = words(for: "pt")

    let me = await session.state.me
    var parcel = Parcel(server: "", person: me, choice: .put)
    parcel.bots = [bot.id]
    parcel.note = "echo compartilhado"
    try Data("uma foto".utf8).write(to: shelf.room(for: parcel.id, at: 0).appending(path: "foto.txt"))
    parcel.files = ["foto.txt"]
    shelf.keep(parcel)

    #expect(await session.deliver(parcel, from: shelf, words, pageWords(for: "pt")) == .sent)
    #expect(await session.deliver(parcel, from: shelf, words, pageWords(for: "pt")) == .sent)
    let conversation = parcel.conversationId
    await session.open(conversation)
    let told = try await until(session, "told") {
        $0.conversations[conversation]?.attachments.contains { $0.name == "foto.txt" } == true
    }
    #expect(told.conversations[conversation]?.messages.filter { $0.agentId == nil }.count == 1)

    let kept = Parcel(server: "", person: me, choice: .keep, text: "Lista do mercado\nleite")
    #expect(await session.deliver(kept, from: shelf, words, pageWords(for: "pt")) == .sent)
    await session.read(Questions.files)
    _ = try await until(session, "kept") {
        $0.answer(Questions.files)?.files.contains { $0.name == "Lista do mercado.txt" } == true
    }
    await session.stop()
}
