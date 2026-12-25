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
private func given() throws -> (place: Place, code: String) {
    let environment = ProcessInfo.processInfo.environment
    let origin = try #require(environment["ANARCHY_ORIGIN"], "set ANARCHY_ORIGIN")
    let code = try #require(environment["ANARCHY_CODE"], "set ANARCHY_CODE")
    guard case .good(let place) = address(of: origin) else { throw Unmet(what: "a good address, not \(origin)") }
    return (place, code)
}

private func owner() async throws -> Server {
    let (place, code) = try given()
    let entry = await door.enter(place, code: code)
    guard case .entered(let server) = entry else { throw Unmet(what: "coming in: \(entry)") }
    return server
}

private func joined(_ server: Server) async throws -> Session {
    let session = await Session(door: door, server: server, store: Memory(), zone: "America/Sao_Paulo")
    await session.start()
    _ = try await until(session, "online") { $0.link == .online && $0.workspace != nil }
    return session
}

@Test func theAppTalksWithTheRealServer() async throws {
    let (place, code) = try given()
    #expect(await door.enter(place, code: code == "000000" ? "000001" : "000000") == .wrong)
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
    let origin = try given().place.origin

    var knock = URLRequest(url: try #require(URL(string: "\(origin)/session")))
    knock.httpMethod = "POST"
    knock.setValue(origin, forHTTPHeaderField: "Origin")
    knock.setValue("application/json", forHTTPHeaderField: "Content-Type")
    knock.httpBody = Data(json(["invite": .text(token), "name": .text("Bia")]).utf8)
    let (_, response) = try await URLSession(configuration: .ephemeral).data(for: knock)
    let set = try #require((response as? HTTPURLResponse)?.value(forHTTPHeaderField: "Set-Cookie"))
    let cookie = String(set.prefix { $0 != ";" })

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
