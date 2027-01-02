// Who came in, from where, and what was refused (web/src/settings/EntriesCard.svelte).
import AnarchyShared
import SwiftUI

/// The newest ones are on the screen; the file that is handed out has them all.
private let shownLines = 6

struct LoginsRecord: View {
    @Environment(\.words) private var words
    @Environment(\.pages) private var pages
    let graph: Graph
    /// The line said not to be who it claims, while that is confirmed.
    @State var doubted: LoginLine?
    @State var out: Outgoing?

    var body: some View {
        FromServer(graph: graph, answers: [LoginLine].self, command: .entries(), field: "entries") {
            lines, change in
            let drawn = drawing(of: .registro)
            TitledCard(art: drawn.art, tone: drawn.tone, title: title(of: .registro, pages)) {
                if !lines.isEmpty {
                    PillButton(text: pages.record_download, height: 44) {
                        let file = recordFile(lines.map { (said($0), detail($0)) })
                        out = outgoing(file, named: pages.record_file)
                    }
                    .accessibilityIdentifier("downloadRecord")
                }
            } content: {
                if lines.isEmpty { Note(pages.record_none) }
                ForEach(lines.prefix(shownLines)) { line in
                    DetailRow(title: said(line), detail: detail(line)) {
                        let drawn = look(line.kind)
                        Tile(art: drawn.art, tone: drawn.tone, size: 32)
                    } end: {
                        if line.open { Icon(art: Icons.chevronRight, ink: Tint.muted, size: 16) }
                    }
                    .opening(line.open ? { doubted = line } : nil)
                }
                Note(pages.record_kept)
            }
            .sheet(item: $doubted) { line in doubt(line) { change([.disownEntry(line.id)]) } }
        }
        .sheet(item: $out) { SystemShare(file: $0.file) }
    }

    private func doubt(_ line: LoginLine, disown: @escaping () -> Void) -> some View {
        SheetBox(title: pages.record_notMeTitle) {
            Text(said(line)).letters(Letters.s15, .medium)
            Note(detail(line))
            Note(pages.record_notMeText)
            if graph.team.owns && line.personId == graph.team.me { Note(pages.record_notMeOwner) }
            PillButton(text: pages.record_notMe, fill: .danger, wide: true) {
                doubted = nil
                disown()
            }
            .accessibilityIdentifier("confirm")
            PillButton(text: words.cancel, fill: .quiet, wide: true) { doubted = nil }
        }
    }

    /// The name of another person, nothing of the one who reads.
    private func other(_ id: String) -> String? {
        graph.team.otherPerson(id).map { $0.isEmpty ? words.owner : $0 }
    }

    private func said(_ line: LoginLine) -> String {
        line.title(other(line.personId) ?? "", pages)
    }

    private func detail(_ line: LoginLine) -> String {
        // One who did it to themselves is named once, in the title.
        let by = line.by == line.personId ? nil : line.by.flatMap(other)
        return line.detail(when: words.writtenAt(line.at), by: by, pages)
    }

    private func look(_ kind: String) -> (art: Art, tone: String) {
        switch kind {
        case "entered", "invited": (Icons.logIn, "blue")
        case "wrongCode", "refused": (Icons.triangleAlert, "orange")
        case "codeChanged": (Icons.key, "yellow")
        default: (Icons.users, "violet")
        }
    }
}
