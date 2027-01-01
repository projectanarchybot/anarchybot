// The files of the person on a phone (web/src/files): the folders, the files and what was done to one. Its
// content is shown by the viewer of the system.
import AnarchyShared
import QuickLook
import SwiftUI
import UniformTypeIdentifiers

private let indent = 16.0
/// The places outside the web offers to link, by the names of their makers.
private let elsewherePlaces = [(brand: "google-drive", name: "Google Drive"), (brand: "onedrive", name: "OneDrive")]

/// How a kind of file is drawn.
private func looked(_ sort: FileSort) -> (art: Art, tone: String) {
    switch sort {
    case .picture: (Icons.image, "orange")
    case .sheet: (Icons.fileText, "green")
    case .pdf: (Icons.fileText, "red")
    case .text: (Icons.fileText, "blue")
    case .other: (Icons.fileText, "field")
    }
}

/// A place outside, as what opens its sheet.
private struct Place: Identifiable {
    let id: String
}

struct FilesScreen: View {
    @Environment(\.words) var words
    @Environment(\.pages) var pages
    let graph: Graph
    @State var typed = ""
    @State var folderId: String?
    @State var opened: FileEntry?
    @State var creating = false
    @State var naming: FileFolder?
    @State var options: FileFolder?
    @State var moving: FileEntry?
    @State var elsewhere: Place?
    @State var choosing = false
    @State var sending = 0
    @State var failure = ""

    private var search: String { typed.trimmingCharacters(in: .whitespaces) }

    var body: some View {
        let team = graph.team
        let all = team.answer(Questions.files)?.after(team.writes)
        let found = search.isEmpty ? nil : team.answer(Questions.foundFiles(search))
        let folders = all?.folders ?? []
        let folder = folders.first { $0.id == folderId }
        let shown =
            search.isEmpty
            ? (all?.files ?? []).filter { folder == nil || $0.folder == folder?.id } : found?.files ?? []
        VStack(spacing: 0) {
            Header(title: words.apps["arquivos"] ?? "") {
                if !team.watches {
                    PillButton(text: sending > 0 ? pages.shelf_bringing : pages.shelf_bring, height: 44) {
                        choosing = true
                    }
                    .disabled(sending > 0)
                    .accessibilityIdentifier("bringFile")
                }
            }
            Listing(graph: graph, spacing: 2, failed: failure) {
                PillField(hint: pages.shelf_search, text: $typed, leading: Icons.search)
                tree(folders, folder, total: all?.total ?? 0)
                ForEach(elsewherePlaces, id: \.brand) { outside($0.name, brand: $0.brand) }
                if all != nil && shown.isEmpty && (search.isEmpty || found != nil) {
                    Text(search.isEmpty ? pages.shelf_empty : pages.shelf_nothingFound)
                        .letters()
                        .foregroundStyle(Tint.muted)
                        .padding(.horizontal, 12)
                        .padding(.vertical, 16)
                }
                ForEach(shown) { line($0, folders) }
                    .padding(.top, 2)
            }
        }
        .privacySensitive()
        .task(id: "\(team.workspace?.filesRev ?? 0) \(team.workspace?.itemsRev ?? 0) \(search)") {
            let asked = search
            graph.tell {
                $0.read(Questions.files)
                if !asked.isEmpty { $0.read(Questions.foundFiles(asked)) }
            }
        }
        .fileImporter(isPresented: $choosing, allowedContentTypes: [.item], allowsMultipleSelection: true) { result in
            failure = ""
            sending += graph.bring((try? result.get()) ?? [], into: folder?.id) { why in
                sending -= 1
                if !why.isEmpty { failure = why }
            }
        }
        .sheet(item: $opened) { file in
            FileSheet(graph: graph, file: (all?.files ?? []).first { $0.id == file.id } ?? file)
        }
        .sheet(item: $elsewhere) { place in
            SheetBox(title: pages.shelf_linkTitle(place.id)) {
                Text(pages.shelf_linkMissing(place.id)).letters().foregroundStyle(Tint.muted)
                Submit(text: pages.shelf_close) { elsewhere = nil }
            }
        }
        .sheet(isPresented: $creating) {
            NameSheet(title: pages.shelf_newFolder) { name in
                let id = newId()
                send(.putFileFolder(id, name: name, parent: folder?.id))
                folderId = id
            }
        }
        .sheet(item: $naming) { one in
            NameSheet(title: pages.shelf_renameFolder, name: one.name) {
                send(.putFileFolder(one.id, name: $0, parent: one.parent))
            }
        }
        .sheet(item: $options) { one in
            ChoiceSheet(
                title: one.name,
                choices: [
                    Choice(name: pages.shelf_renameFolder) { naming = one },
                    Choice(name: pages.shelf_removeFolder, danger: true) { send(.removeFileFolder(one.id)) },
                ])
        }
        .sheet(item: $moving) { one in
            ChoiceSheet(title: titleOf(one.name), choices: places(one, folders))
        }
    }

    private func send(_ command: Command) {
        graph.tell { $0.write(command) }
    }

    /// Where a file may be moved to.
    private func places(_ file: FileEntry, _ folders: [FileFolder]) -> [Choice] {
        let into = folders.filter { $0.id != file.folder }.map { to in
            Choice(name: pages.shelf_moveTo(to.name)) { send(.moveFile(file.id, to: to.id)) }
        }
        guard file.folder != nil else { return into }
        return into + [Choice(name: pages.shelf_takeOut) { send(.moveFile(file.id, to: nil)) }]
    }

    @ViewBuilder
    private func tree(_ folders: [FileFolder], _ chosen: FileFolder?, total: Int) -> some View {
        HStack {
            Heading(pages.shelf_yours).frame(maxWidth: .infinity, alignment: .leading)
            if !graph.team.watches {
                IconButton(art: Icons.folderPlus, label: pages.shelf_newFolder, size: 44) { creating = true }
                    .accessibilityIdentifier("newFolder")
            }
        }
        .padding(.leading, 10)
        folderLine(pages.shelf_all, count: total, on: chosen == nil, depth: 0) { folderId = nil }
        ForEach(treeOf(folders)) { at in
            folderLine(at.folder.name, count: at.folder.count, on: chosen?.id == at.id, depth: at.depth) {
                folderId = at.id
            } more: {
                if !graph.team.watches {
                    IconButton(art: Icons.ellipsis, label: pages.shelf_folderOptions(at.folder.name), size: 44) {
                        options = at.folder
                    }
                }
            }
        }
        Heading(pages.shelf_elsewhere).padding(EdgeInsets(top: 8, leading: 10, bottom: 4, trailing: 0))
    }

    private func folderLine<More: View>(
        _ name: String, count: Int, on: Bool, depth: Int, choose: @escaping () -> Void,
        @ViewBuilder more: () -> More = { EmptyView() }
    ) -> some View {
        HStack(spacing: 0) {
            Button(action: choose) {
                HStack(spacing: 12) {
                    Icon(art: Icons.folder, ink: on ? Tint.ink : Tint.muted, size: 19)
                    Text(name).letters(Letters.s16, on ? .semibold : .medium).lineLimit(2)
                        .frame(maxWidth: .infinity, alignment: .leading)
                }
                .padding(.leading, 12 + Double(depth) * indent)
                .padding(.trailing, 8)
                .frame(minHeight: 48)
                .contentShape(Rectangle())
            }
            .buttonStyle(.plain)
            .accessibilityLabel("\(name), \(count)")
            .accessibilityAddTraits(on ? .isSelected : [])
            more()
            Note(String(count)).accessibilityHidden(true)
        }
        .padding(.trailing, 12)
        .background { if on { Color.clear.boxed(radius: 16, shade: 0.06) } }
    }

    private func outside(_ place: String, brand: String) -> some View {
        Button {
            elsewhere = Place(id: place)
        } label: {
            HStack(spacing: 12) {
                BrandMark(brand: brand, size: 24) { Icon(art: Icons.folder, ink: Tint.muted, size: 19) }
                Text(place).letters(Letters.s16, .medium).lineLimit(2).frame(maxWidth: .infinity, alignment: .leading)
                Note(pages.shelf_link)
            }
            .padding(.horizontal, 12)
            .frame(minHeight: 48)
            .contentShape(Rectangle())
        }
        .buttonStyle(.plain)
    }

    private func line(_ file: FileEntry, _ folders: [FileFolder]) -> some View {
        let look = looked(sortOf(file))
        let team = graph.team
        return HStack(spacing: 12) {
            Button {
                opened = file
            } label: {
                HStack(spacing: 12) {
                    Tile(art: look.art, tone: look.tone)
                    VStack(alignment: .leading, spacing: 2) {
                        Text(titleOf(file.name)).letters(Letters.s15, .semibold).lineLimit(2)
                        Text(fileLine(file, team, words, pages)).letters(Letters.s13).foregroundStyle(Tint.muted)
                            .lineLimit(2)
                    }
                    .frame(maxWidth: .infinity, alignment: .leading)
                }
                .padding(.leading, 12)
                .frame(minHeight: 64)
                .contentShape(Rectangle())
            }
            .buttonStyle(.plain)
            if !team.watches && (file.folder != nil || folders.contains { $0.id != file.folder }) {
                IconButton(art: Icons.ellipsis, label: pages.shelf_fileOptions(titleOf(file.name)), size: 44) {
                    moving = file
                }
            }
            if let id = file.agentId {
                let bot = team.agent(id)
                BotFace(shape: bot.shape, tone: tone(bot.color), size: 28)
                    .padding(.trailing, 12)
            }
        }
    }
}

/// One file: opening it, and the versions of a sheet or of a text.
private struct FileSheet: View {
    @Environment(\.words) var words
    @Environment(\.pages) var pages
    let graph: Graph
    let file: FileEntry
    @State var versions = false
    @State var shown: URL?
    @State var failure = ""

    private var sort: FileSort { sortOf(file) }

    var body: some View {
        let team = graph.team
        let history = versions ? team.answer(Questions.fileChanges(file.id)) : nil
        SheetBox(title: titleOf(file.name)) {
            Note(fileLine(file, team, words, pages))
            Text("\(file.name), \(words.fileSize(file.bytes))").letters()
            Submit(text: pages.shelf_download) { open() }
            Failure(text: failure)
            if sort == .sheet || sort == .text {
                PillButton(text: pages.shelf_versions, wide: true) { versions = true }
            }
            if let history { list(history, team) }
        }
        .privacySensitive()
        .quickLookPreview($shown)
        .task(id: "\(versions) \(team.workspace?.filesRev ?? 0)") {
            let id = file.id
            if versions { graph.tell { $0.read(Questions.fileChanges(id)) } }
        }
    }

    private func open() {
        failure = ""
        Task {
            let path = file.conversationId == nil ? "documents" : "files"
            shown = await graph.fetched("/\(path)/\(file.id)", as: file.name)
            if shown == nil { failure = words.pill_offline }
        }
    }

    private func send(_ command: Command) {
        graph.tell { $0.write(command) }
    }

    @ViewBuilder
    private func list(_ history: [ShelfChange], _ team: TeamState) -> some View {
        if history.isEmpty { Text(pages.shelf_noVersions).letters().foregroundStyle(Tint.muted) }
        ForEach(history) { change in
            let who = authorName(team, pages, person: change.person, agent: change.agent)
            let day = fileDay(change.at, words, pages)
            let time = clock(change.at, locale: Locale(identifier: words.language))
            HStack(spacing: 12) {
                VStack(alignment: .leading, spacing: 2) {
                    Text(change.cell.map { "\($0): \(pages.shelf_was(change.before, change.after))" } ?? who)
                        .letters().lineLimit(2)
                    Note("\(change.cell == nil ? "" : "\(who), ")\(day), \(time)")
                }
                .frame(maxWidth: .infinity, alignment: .leading)
                if change.cell == nil && !team.watches && change.seq != history.first?.seq {
                    PillButton(text: pages.shelf_backTo, height: 44) { send(.restoreText(file.id, seq: change.seq)) }
                }
            }
        }
        if !team.watches && !history.isEmpty {
            if sort == .sheet {
                PillButton(text: pages.shelf_undo, wide: true) {
                    send(.undoCell(file.id, comma: words.language.hasPrefix("pt")))
                }
            } else {
                PillButton(text: pages.shelf_asItArrived, fill: .quiet, wide: true) {
                    send(.restoreText(file.id, seq: 0))
                }
            }
        }
    }
}
