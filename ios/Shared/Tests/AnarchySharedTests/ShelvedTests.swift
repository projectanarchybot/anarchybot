// What the page of files makes of what was read: how a file is named and told, the tree of the folders and what
// was moved here before the server says so.
import Foundation
import Testing

@testable import AnarchyShared

private func file(_ name: String, kind: String = "", folder: String? = nil) -> FileEntry {
    FileEntry(
        id: name, name: name, extension: URL(filePath: name).pathExtension, kind: kind, folder: folder)
}

@Test func aFileIsDrawnByWhatItIsAndNamedWithoutItsEnding() {
    let sorts = [
        file("foto.png", kind: "image"), file("Gastos.XLSX"), file("contrato.pdf"), file("notas.md"),
        file("pacote.zip"),
    ].map(sortOf)

    #expect(sorts == [.picture, .sheet, .pdf, .text, .other])
    #expect(titleOf("Roteiro de três dias.docx") == "Roteiro de três dias")
    #expect(titleOf(".env") == ".env")
    #expect(titleOf("v1.2 final") == "v1.2 final")
}

@Test func theFoldersAreReadFromTopToBottomEachWithItsDepth() {
    let folders = [
        FileFolder(id: "b", name: "Bancos", parent: "a"), FileFolder(id: "a", name: "Contas"),
        FileFolder(id: "c", name: "Casa"),
    ]

    #expect(treeOf(folders).map(\.folder.id) == ["a", "b", "c"])
    #expect(treeOf(folders).map(\.depth) == [0, 1, 0])
}

@Test func whatWasMovedAndNamedHereShowsAtOnce() {
    let list = FileList(
        folders: [FileFolder(id: "a", name: "Contas"), FileFolder(id: "old", name: "Velhas")], total: 1,
        files: [file("nota.txt", folder: "old")])
    let writes = [
        Command.moveFile("nota.txt", to: "a"), .putFileFolder("n", name: "Viagem", parent: "a"),
        .putFileFolder("a", name: "Boletos"), .removeFileFolder("old"),
    ].map { Write(command: $0) }

    let after = list.after(writes)

    #expect(after.files.map(\.folder) == ["a"])
    #expect(after.folders.map(\.name) == ["Boletos", "Viagem"])
    #expect(after.folders.last?.parent == "a")
}

@Test func theLineOfAFileSaysWhatItIsWhoChangedItAndWhen() throws {
    var calendar = Calendar(identifier: .gregorian)
    calendar.timeZone = try #require(TimeZone(identifier: "America/Sao_Paulo"))
    let now = try #require(Days.moment("2027-01-08", "12:00", calendar))
    var state = TeamState()
    state.workspace = Workspace(agents: [Agent(id: "lia", name: "Lia")])
    let words = words(for: "pt")
    let pages = pageWords(for: "pt")
    let said = { (one: FileEntry) in
        fileLine(one, state, words, pages, now: Date(timeIntervalSince1970: Double(now) / 1000), calendar: calendar)
    }
    var picture = file("foto.png", kind: "image")
    picture.made = true
    picture.agentId = "lia"
    var sheet = file("gastos.csv")
    sheet.at = try #require(Days.moment("2027-01-07", "09:00", calendar))
    sheet.pages = 2
    sheet.changedBy = ChangedBy(person: "owner", agent: "lia")

    #expect(said(picture) == "\(pages.shelf_picture), \(pages.shelf_madeBy("Lia"))")
    #expect(
        said(sheet)
            == [
                pages.shelf_sheet, pages.shelf_pages(2), pages.shelf_both(pages.shelf_you, "Lia"),
                pages.things_yesterday.lowercased(),
            ].joined(separator: ", "))
}
