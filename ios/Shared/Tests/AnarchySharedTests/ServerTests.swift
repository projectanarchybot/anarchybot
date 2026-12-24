// The client of the app against the real server with the imitated engine, as the End to end workflow has
// it. ANARCHY_ORIGIN and ANARCHY_CODE say where it is.
import Foundation
import Testing

@testable import AnarchyShared

private let patience = Duration.seconds(30)

@TeamActor
private final class Memory: Store {
    private var held: [Command] = []

    func load() -> Kept { Kept(conversations: []) }
    func keep(_: Workspace) {}
    func keep(_: Home) {}
    func keep(_: Conversation) {}
    func keepOnly(_: Set<String>) {}
    func erase() { held = [] }
    func waiting() -> [Command] { held }

    func hold(_ command: Command) {
        if !held.contains(where: { $0.messageId == command.messageId }) { held.append(command) }
    }

    func release(_ command: Command) {
        held.removeAll { $0.messageId == command.messageId }
    }
}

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

@Test func theAppTalksWithTheRealServer() async throws {
    let environment = ProcessInfo.processInfo.environment
    let origin = try #require(environment["ANARCHY_ORIGIN"], "set ANARCHY_ORIGIN")
    let code = try #require(environment["ANARCHY_CODE"], "set ANARCHY_CODE")
    guard case .good(let place) = address(of: origin) else {
        Issue.record("bad address \(origin)")
        return
    }
    let door = Door(device: "anarchy-ios (iPhone; test)")
    #expect(await door.enter(place, code: code == "000000" ? "000001" : "000000") == .wrong)
    let entry = await door.enter(place, code: code)
    guard case .entered(let server) = entry else {
        Issue.record("did not enter: \(entry)")
        return
    }
    let session = await Session(door: door, server: server, store: Memory(), zone: "America/Sao_Paulo")
    await session.start()
    _ = try await until(session, "online") { $0.link == .online && $0.workspace != nil }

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
