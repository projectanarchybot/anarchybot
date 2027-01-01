// What the app and the widgets have in common: a press counts once, and leaving empties it all.
import Foundation
import Testing

@testable import AnarchyShared

private func folder() -> URL {
    FileManager.default.temporaryDirectory.appendingPathComponent("shelf-\(UUID().uuidString)")
}

private func press(_ target: String, made: Int64 = 1) -> Pending {
    let act = Act(deed: .done, target: target, kind: "task", version: 1)
    return Pending(server: "https://casa.exemplo.com", person: "owner", act: act, made: made)
}

@Test func pressedTwiceItIsKeptOnce() {
    let shelf = Shelf(folder: folder())
    defer { shelf.forget() }
    shelf.press(press("t"))
    shelf.press(press("t", made: 2))
    #expect(shelf.pending == [press("t")])
}

@Test func whatTheServerTookLeaves() {
    let shelf = Shelf(folder: folder())
    defer { shelf.forget() }
    shelf.press(press("a"))
    shelf.press(press("b"))
    shelf.settle([press("a")])
    #expect(shelf.pending == [press("b")])
}

@Test func leavingEmptiesEverything() {
    let shelf = Shelf(folder: folder())
    shelf.keep(Snapshot(server: "https://casa.exemplo.com", workspace: Workspace(), language: "pt"))
    shelf.keep(Fetched(server: "https://casa.exemplo.com", person: "owner", at: 1))
    shelf.press(press("t"))
    shelf.forget()
    #expect(shelf.snapshot == nil)
    #expect(shelf.fetched == Fetched())
    #expect(shelf.pending.isEmpty)
}

@Test func theIdOfAPressIsAlwaysTheSameAndOfTheShapeOfTheServer() {
    #expect(madeId("add:pão") == madeId("add:pão"))
    #expect(madeId("add:pão") != madeId("add:leite"))
    #expect(madeId("x").count == 32)
    #expect(madeId("x").allSatisfy { $0.isHexDigit })
}
