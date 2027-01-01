// What another app shares: what it is kept as, what is written of it to a bot and that it waits on the device
// until it went.
import Foundation
import Testing

@testable import AnarchyShared

@Test func aNameFromOutsideStaysInsideItsFolder() {
    #expect(safeName("../../etc/passwd") == "passwd")
    #expect(safeName(".oculto") == "oculto")
    #expect(safeName("a\u{0}b\n.txt") == "ab.txt")
    #expect(safeName("  ") == "file")
    #expect(safeName(String(repeating: "x", count: 200) + ".pdf").count == longestSharedName)
    #expect(safeName(String(repeating: "x", count: 200) + ".pdf").hasSuffix(".pdf"))
}

@Test func theTitleAndTheAddressAreSaidOnce() {
    let address = "https://exemplo.com/receita"

    #expect(sharedText(["Receita", "Receita\n\(address)", address]) == "Receita\n\(address)")
    #expect(sharedText(["", "  oi  "]) == "oi")
    #expect(sharedText([String(repeating: "a", count: longestSharedText + 10)]).count == longestSharedText)
}

@Test func whatIsWrittenToABotHasWhatWasAskedTheNoteAndWhatCame() {
    let words = words(for: "pt")
    var parcel = Parcel(server: "s", person: "owner", choice: .decide, text: "https://exemplo.com")

    parcel.note = " para sábado "
    #expect(parcel.written(words) == "\(words.share_decideRequest)\n\npara sábado\n\nhttps://exemplo.com")
    parcel.choice = .put
    #expect(parcel.written(words) == "para sábado\n\nhttps://exemplo.com")
    parcel.note = ""
    #expect(parcel.written(words) == "\(words.share_putRequest)\n\nhttps://exemplo.com")
}

@Test func aTextKeptInFilesIsNamedByItsFirstLine() {
    let pages = pageWords(for: "pt")

    #expect(noteName("Lista de compras\nleite", pages) == "Lista de compras.txt")
    #expect(noteName("https://exemplo.com/a/b", pages) == "exemplo.com.txt")
    #expect(noteName("///", pages) == "\(pages.shelf_text).txt")
}

@Test func aParcelWaitsOnTheDeviceWithItsFilesUntilItIsDropped() throws {
    let folder = FileManager.default.temporaryDirectory.appending(path: newId())
    defer { try? FileManager.default.removeItem(at: folder) }
    let shelf = Shelf(folder: folder)
    var parcel = Parcel(server: "s", person: "owner", choice: .keep)
    let file = try shelf.room(for: parcel.id, at: 0).appending(path: "nota.txt")
    try Data("uma nota".utf8).write(to: file)
    parcel.files = ["nota.txt"]

    shelf.keep(parcel)

    #expect(shelf.parcels == [parcel])
    #expect(shelf.files(of: parcel).map(\.name) == ["nota.txt"])
    #expect(FileManager.default.fileExists(atPath: shelf.files(of: parcel)[0].file.path))
    shelf.drop(parcel)
    #expect(shelf.parcels.isEmpty)
    #expect(!FileManager.default.fileExists(atPath: file.path))
}

@Test func whatWasCopiedAndNeverSentIsClearedAfterADay() throws {
    let folder = FileManager.default.temporaryDirectory.appending(path: newId())
    defer { try? FileManager.default.removeItem(at: folder) }
    let shelf = Shelf(folder: folder)
    let left = try shelf.room(for: "left", at: 0)
    let waiting = Parcel(server: "s", person: "owner", choice: .keep, text: "oi")
    shelf.keep(waiting)

    shelf.sweep(now: Date())
    #expect(FileManager.default.fileExists(atPath: left.path))
    shelf.sweep(now: Date(timeIntervalSinceNow: 2 * 86_400))
    #expect(!FileManager.default.fileExists(atPath: left.path))
    // What the person sent waits however long it takes.
    #expect(shelf.parcels == [waiting])
}

@Test func aMessageIsPutInAConversationThereIsOrInOneBegunWithABotThatHasNone() {
    var state = TeamState()
    state.workspace = Workspace()
    state.workspace?.agents = [Agent(id: "n"), Agent(id: "p")]
    state.workspace?.conversations = [ConversationSummary(id: "c", title: "Viagem", agentIds: ["n"])]

    let targets = shareTargets(state)

    #expect(targets.map(\.id) == ["c", "p"])
    var parcel = Parcel(server: "s", person: "eu", choice: .put)
    let begun = parcel.conversationId
    parcel.aim(targets.last, helper: "n")
    #expect(!parcel.existing && parcel.bots == ["p"] && parcel.conversationId == begun)
    parcel.aim(targets.first, helper: "n")
    #expect(parcel.existing && parcel.conversationId == "c")

    var asked = Parcel(server: "s", person: "eu", choice: .decide)
    asked.aim(targets.first, helper: "n")
    #expect(!asked.existing && asked.bots == ["n"])
}
