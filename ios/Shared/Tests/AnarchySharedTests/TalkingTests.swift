// What the list of conversations and one conversation work out by themselves: what a reply quotes, what the
// person did to the order before the server says it, what the list shows and what a recording keeps.
import Foundation
import Testing

@testable import AnarchyShared

/// A reply must show words a person read, never the marks of Markdown, and no longer than the web takes.
@Test(
    arguments: zip(
        [
            "Comprei o pão. O leite acabou.", "\n## **Lista** da `semana`\n\n- pão", "- [ ] pão\n- leite",
            "> [a receita](https://exemplo.com)", "| Item | Preço |\n|---|---|\n| pão | 2 |", "```sh\nls -la\n```",
            "\n---\n```\n```",
        ],
        ["Comprei o pão.", "Lista da semana", "pão", "a receita", "Item Preço", "ls -la", ""]))
func theFirstSentenceStandsForTheAnswer(markdown: String, excerpt: String) {
    #expect(excerptOf(markdown) == excerpt)
}

@Test func aLongLineIsCutWhereTheWebCutsIt() {
    #expect(excerptOf(String(repeating: "a", count: 200)) == String(repeating: "a", count: 80))
}

/// One quoted twice, or an eleventh, would have the server refuse the whole message.
@Test func aReplyIsNeverRepeatedAndTenAtMost() {
    var quoting: [Quote] = []
    for number in 0..<12 { quoting = quoting.replying(to: Message(id: "m\(number)", text: "linha \(number)")) }
    quoting = quoting.replying(to: Message(id: "m11", text: "linha 11")).replying(to: Message(id: "x", text: "---"))

    #expect(quoting.map(\.messageId) == (2..<12).map { "m\($0)" })
}

@Test func aReplyCarriesWhatItIsAboutAndAPlainMessageSaysNothingOfIt() {
    let about = [Quote(messageId: "m1", piece: "o pão")]

    #expect(
        Commands.send("c", messageId: "m2", text: "sim", quotes: about).frame(1)
            .contains(#""quotes":[{"messageId":"m1","piece":"o pão"}]"#))
    #expect(!Commands.send("c", messageId: "m2", text: "sim").frame(1).contains("quotes"))
}

private func written(_ command: Command) -> Write { Write(command: command) }

/// What was pinned, marked or hidden without network has to show at once.
@Test func whatThePersonDidToTheListShowsBeforeTheServerSaysIt() {
    let before = Arrangement(bots: [.init(id: "lia", pinned: false), .init(id: "nina", pinned: false)])

    let after = before.after([
        written(.arrange("bot", "nina", pinned: true, before: "lia")),
        written(.arrange("group", "g", pinned: true)),
        written(.arrange("unread", "c", pinned: true)),
        written(.mute("bot", "lia", lasting: "hour")),
        written(.shelve("lia", folderId: "f")),
        written(.hide(["rui"], hidden: true)),
    ])

    #expect(after.bots.map(\.id) == ["nina", "lia"])
    #expect(after.bots.first?.pinned == true)
    #expect(after.groups == ["g"])
    #expect(after.unread == ["c"])
    #expect(after.muted.map(\.id) == ["lia"])
    #expect(after.shelved == [.init(id: "lia", folder: "f")])
    #expect(after.hidden == ["rui"])

    let undone = after.after([
        written(.arrange("unread", "c", pinned: false)), written(.mute("bot", "lia")),
        written(.shelve("lia", folderId: nil)), written(.hide(["rui"], hidden: false)),
        written(.arrange("group", "g", pinned: false)),
    ])

    #expect(undone.unread.isEmpty && undone.muted.isEmpty && undone.shelved.isEmpty)
    #expect(undone.hidden.isEmpty && undone.groups.isEmpty)
}

private func house() -> TeamState {
    var state = TeamState()
    state.workspace = Workspace(
        agents: [
            Agent(id: "nina", name: "Nina"), Agent(id: "lia", name: "Lia"), Agent(id: "ivo", name: "Ivo"),
            Agent(id: "rui", name: "Rui"),
        ],
        modes: [Mode(personId: "owner", assistantId: "lia")],
        conversations: [
            ConversationSummary(id: "feira", title: "Feira", agentIds: ["nina", "ivo"]),
            ConversationSummary(id: "obra", title: "Obra", agentIds: ["nina", "ivo"]),
            ConversationSummary(id: "n2", title: "Aluguel", agentIds: ["nina"]),
            ConversationSummary(id: "n1", title: "Antigo", agentIds: ["nina"]),
            ConversationSummary(id: "guardada", title: "Viagem", agentIds: ["ivo"], folderId: "f"),
        ],
        folders: [Folder(id: "f", name: "Casa"), Folder(id: "vazia", name: "Vazia")])
    state.order = Arrangement(
        groups: ["obra"], hidden: ["rui"], shelved: [.init(id: "ivo", folder: "f"), .init(id: "lia", folder: "f")])
    return state
}

/// A bot kept in a folder or hidden must not show twice, nor the assistant leave the top.
@Test func theListHasEachLineOnceAndWhereThePersonKeptIt() {
    let list = ContactList(house())

    #expect(list.bots.map(\.id) == ["lia", "nina"])
    #expect(list.shelves.map(\.folder.id) == ["f"])
    #expect(list.shelves.first?.bots.map(\.id) == ["ivo"])
    #expect(list.hidden.map(\.id) == ["rui"])
    #expect(list.latest["nina"]?.id == "n2")
    #expect(list.groups.map(\.id) == ["obra", "feira"])
    #expect(list.older.map(\.id) == ["n1"])
    #expect(list.inside("f").map(\.id) == ["guardada"])
    #expect(list.pinned == ["obra"])
}

/// A move that would change nothing is not offered.
@Test func eachLineIsOfferedOnlyTheMovesThatDoSomething() {
    let first = Movable(kind: .bot, id: "a", name: "Lia", conversationId: nil, rows: ["a", "b"])
    let free = Movable(kind: .group, id: "a", name: "Feira", conversationId: nil, rows: ["a", "b"])

    #expect(first.moves(pinned: []).map(\.move) == [.pin, .down])
    #expect(first.moves(pinned: ["a"]).map(\.move) == [.unpin, .down])
    #expect(free.moves(pinned: []).map(\.move) == [.pin])
    // Going down lands ahead of whoever comes after the one it passes: nobody, here.
    #expect(first.moves(pinned: []).last?.before == nil)
}

@Test func theSearchCallsABotByNameAndKeepsWhatIsLeftToReadOrPinned() {
    var state = house()
    state.order.unread = ["n2"]
    let words = words(for: "pt")

    #expect(SearchHit.bots(state, words, named: "ni").map(\.conversationId) == ["n2"])
    #expect(SearchHit.bots(state, words, named: "zz").isEmpty)
    #expect(SearchHit.kept(state, unread: true, typed: "").map(\.id) == ["n2"])
    #expect(SearchHit.kept(state, unread: false, typed: "").map(\.id) == ["obra"])
    #expect(SearchHit.kept(state, unread: false, typed: "feira").isEmpty)
}

@Test func whatWasSaidGoesAfterWhatWasTypedWithoutTheFullStop() {
    #expect(dictated("Compra ", " leite.") == "Compra leite")
    #expect(dictated("", "Bom dia!") == "Bom dia")
}

/// Buttons under an answer still being written, or after what was no greeting, would be noise.
@Test func onlyAShortMessageThatWasAnsweredMayBeAGreeting() {
    let greeting = Message(id: "oi", text: "bom dia")
    let answer = Message(id: "ola", agentId: "nina", text: "Bom dia!")
    var writing = answer
    writing.open = true

    #expect(greetedIn([greeting, answer]) == "oi")
    #expect(greetedIn([greeting]) == nil)
    #expect(greetedIn([greeting, writing]) == nil)
    let long = Message(id: "l", text: "bom dia, me lembra de pagar a conta de luz")
    #expect(greetedIn([long, answer]) == nil)
    #expect(greetedIn([answer, greeting]) == nil)
}

/// A header that does not say how much sound there is would have the server hear nothing.
@Test func aRecordingGoesToItsFileAsItIsHeard() throws {
    let file = FileManager.default.temporaryDirectory.appendingPathComponent("\(newId()).wav")
    defer { try? FileManager.default.removeItem(at: file) }
    let recording = try WaveFile(file)
    try recording.add(Data(repeating: 1, count: 3200))
    try recording.add(Data(repeating: 2, count: 3200))
    #expect(try recording.finish())

    let kept = try Data(contentsOf: file)
    #expect(kept.count == 44 + 6400)
    #expect(String(decoding: kept.prefix(4), as: UTF8.self) == "RIFF")
    #expect([UInt8](kept[4..<8]) == [0x24, 0x19, 0, 0])
    #expect([UInt8](kept[24..<28]) == [0x80, 0x3E, 0, 0])
    #expect([UInt8](kept[40..<44]) == [0x00, 0x19, 0, 0])
}

@Test func aRecordingOfNothingIsNoRecording() throws {
    let file = FileManager.default.temporaryDirectory.appendingPathComponent("\(newId()).wav")
    let recording = try WaveFile(file)

    #expect(try recording.finish() == false)
    #expect(!FileManager.default.fileExists(atPath: file.path))
}

@Test func aFormSaysItsDayAsPeopleDo() {
    let pages = pageWords(for: "pt")
    // The 10th of June of 2026, at noon in UTC.
    let arrived: Int64 = 1_781_092_800_000
    var calendar = Calendar(identifier: .gregorian)
    calendar.timeZone = TimeZone(identifier: "UTC") ?? .current

    let near = pages.dayOfForm("2026-06-12", arrived: arrived, words(for: "pt"), calendar)
    #expect(near == pages.flowForm_onDay("sexta-feira", "12", "junho", true))
    let far = pages.dayOfForm("2026-08-01", arrived: arrived, words(for: "pt"), calendar)
    #expect(far == pages.flowForm_onDay("sábado", "1", "agosto", false))
    #expect(pages.dayOfForm("depois", arrived: arrived, words(for: "pt"), calendar) == "depois")
}
