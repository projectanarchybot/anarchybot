import Foundation
import Testing

@testable import AnarchyShared

private let open = Conversation(id: "c", messages: [Message(id: "m", agentId: "b", open: true)])

private func after(_ events: Event...) throws -> Conversation {
    try events.reduce(open) { now, event in try #require(now.after(event)) }
}

@Test func anAnswerGrowsAsItComes() throws {
    let step = Step(id: "s", kind: "read", target: "a.txt")

    let now = try after(
        .text(messageId: "m", text: "Bom "), .text(messageId: "m", text: "dia"),
        .stepped(messageId: "m", step: step), .closed(messageId: "m", next: "E agora?"))

    #expect(now.messages.map(\.text) == ["Bom dia"])
    #expect(now.messages.first?.open == false)
    #expect(now.messages.first?.steps == [step])
    #expect(now.messages.first?.next == "E agora?")
}

@Test func anAnswerThatSaidNothingLeaves() throws {
    #expect(try after(.closed(messageId: "m", next: nil)).messages == [])
}

@Test func aMessageThatIsAlreadyThereIsNotRepeated() throws {
    let said = Event.said(Message(id: "n", text: "oi"))

    #expect(try after(said, said).messages.count == 2)
}

@Test func aDeletedConversationIsGone() {
    #expect(open.after(.removed) == nil)
}

private func team(_ agentIds: [String]) -> TeamState {
    var state = TeamState()
    state.link = .online
    state.workspace = Workspace(agents: [Agent(id: "a", name: "Nina"), Agent(id: "b", name: "Beto")])
    state.conversations["c"] = Conversation(id: "c", agentIds: agentIds)
    return state
}

@Test func theAnswerIsExpectedOnlyWhereItIsCertain() {
    #expect(team(["a"]).certainAnswerer("c", "oi") == "a")
    #expect(team(["a", "b"]).certainAnswerer("c", "oi") == nil)
    #expect(team(["a", "b"]).certainAnswerer("c", "@Beto oi") == "b")

    var busy = team(["a"])
    busy.conversations["c"]?.activities = [Activity(agentId: "a", state: "working")]
    #expect(busy.certainAnswerer("c", "oi") == nil)
}

@Test func onlyWhoIsNotLookingIsNamedAboveAMessage() {
    var state = TeamState()
    state.workspace = Workspace(
        me: Me(id: "p"), people: [Person(id: "owner", name: "Ana"), Person(id: "p", name: "Bia")])

    #expect(state.otherPerson(nil) == "Ana")
    #expect(state.otherPerson("p") == nil)
}

@Test func aBotAtWorkIsSaidByItsStepAndElseByTheSubject() {
    var state = team(["a"])
    state.workspace?.conversations = [ConversationSummary(id: "c", title: "Feira")]
    state.workspace?.live = [Live(conversationId: "c", activity: Activity(agentId: "a", state: "working"))]

    #expect(state.busyIn("a") == "c")
    #expect(state.atIt(words(for: "pt"), "a") == "Feira")
    state.workspace?.live[0].activity.step = Doing(kind: "read", target: "a.txt")
    #expect(state.atIt(words(for: "pt"), "a") == "Lendo a.txt")
    #expect([state.busyIn("b"), state.atIt(words(for: "pt"), "b")] == [nil, nil])
}

@TeamActor
@Test func whatWasSeenAndWhatWaitsAreKeptOnTheDevice() throws {
    let file = FileManager.default.temporaryDirectory.appendingPathComponent("\(newId()).db")
    defer { try? FileManager.default.removeItem(at: file) }
    let store = try SqliteStore(file: file)
    let waiting = Commands.send("c", messageId: "m", text: "oi")
    store.keep(open)
    store.keep(Conversation(id: "d"))
    store.keep(Workspace(people: [Person(id: "p", name: "Ana")]))
    store.hold(waiting)
    store.hold(waiting)
    store.keepOnly(["c"])

    let again = try SqliteStore(file: file)

    #expect(again.load().conversations == [open])
    #expect(again.load().workspace?.people.first?.name == "Ana")
    #expect(again.waiting() == [waiting])
    again.release(waiting)
    #expect(store.waiting() == [])
}

@TeamActor
@Test func marksOfTwoThingsAllWaitAndOneRefusedLeavesTheOther() {
    let store = Memory()
    let server = Server(origin: "http://127.0.0.1:1", cookie: "")
    let session = Session(door: Door(device: "test"), server: server, store: store, zone: "UTC")

    session.write(Commands.finishItem("a", done: true))
    session.write(Commands.finishItem("b", done: true))
    #expect(store.waiting().count == 2)

    session.refused(session.state.writes[0].command, reason: "missing")

    #expect(session.state.writes.map { $0.command.fields["id"]?.string } == ["b"])
}
