// The keys the bots use without seeing them and the folder of notes they read
// (web/src/settings/VaultCard.svelte and web/src/ties/NotesCard.svelte).
import AnarchyShared
import SwiftUI

struct SecretOpened: Identifiable {
    /// Nothing keeps one more.
    let kept: VaultSecret?
    var id: String { kept?.id ?? "" }
}

struct VaultCard: View {
    @Environment(\.pages) private var pages
    let graph: Graph
    let secrets: [VaultSecret]
    let reload: @MainActor () -> Void
    @State var opened: SecretOpened?

    var body: some View {
        let drawn = drawing(of: .cofre)
        TitledCard(art: drawn.art, tone: drawn.tone, title: title(of: .cofre, pages)) {
            IconButton(art: Icons.plus, label: pages.vault_add, size: 44, drawn: 16) {
                opened = SecretOpened(kept: nil)
            }
            .accessibilityIdentifier("addSecret")
        } content: {
            ForEach(secrets) { one in
                DetailRow(title: one.name, detail: used(one)) {
                    Text("•••• \(one.end)").letters(Letters.s13).foregroundStyle(Tint.muted)
                }
                .opening { opened = SecretOpened(kept: one) }
            }
            Note(pages.vault_note)
        }
        .sheet(item: $opened) { one in SecretSheet(graph: graph, kept: one.kept, reload: reload) }
    }

    private func used(_ one: VaultSecret) -> String {
        one.agentIds.isEmpty ? pages.vault_unused : pages.vault_usedBy(graph.botNames(one.agentIds))
    }
}

private struct SecretSheet: View {
    @Environment(\.pages) private var pages
    let graph: Graph
    let kept: VaultSecret?
    let reload: @MainActor () -> Void
    @State var name = ""
    /// Lives only while the sheet is open.
    @State var value = ""
    @State var agentIds: [String] = []
    @State var removing = false

    private var named: String { name.trimmingCharacters(in: .whitespaces) }

    var body: some View {
        AskingForm(
            graph: graph, title: kept == nil ? pages.vault_add : pages.vault_change, submit: pages.sites_keepIt,
            ready: !named.isEmpty && (kept != nil || !value.isEmpty), kept: reload, commands: asked
        ) { send in
            FieldLabel(pages.sites_name)
            PillField(hint: pages.sites_name, text: $name).accessibilityIdentifier("secretName")
            let asked = kept == nil ? pages.vault_value : pages.vault_newValue
            FieldLabel(asked)
            PillField(hint: kept == nil ? asked : pages.keepEmpty, asks: asked, text: $value, secret: true)
                .accessibilityIdentifier("secretValue")
            WhoUses(graph: graph, title: pages.vault_who, chosen: $agentIds)
            if let kept {
                PillButton(text: pages.vault_remove, fill: .danger, wide: true) { removing = true }
                    .sheet(isPresented: $removing) {
                        Confirm(
                            title: pages.vault_removeTitle(kept.name), text: pages.vault_removeText,
                            confirm: pages.vault_remove
                        ) { send([.removeSecret(kept.id)]) }
                    }
            }
        }
        .onAppear {
            name = kept?.name ?? ""
            agentIds = kept?.agentIds ?? []
        }
    }

    private func asked() -> [Command] {
        [.putSecret(id: kept?.id ?? newId(), name: named, value: value, agentIds: agentIds)]
    }
}

/// The folders found on the server, to be chosen with no typing.
struct NotesCard: View {
    @Environment(\.pages) private var pages
    let graph: Graph

    var body: some View {
        FromServer(graph: graph, answers: NotesShelf.self, command: .notesFolder(), field: "notesFolder") {
            shelf, change in
            let drawn = drawing(of: .notas)
            TitledCard(art: drawn.art, tone: drawn.tone, title: title(of: .notas, pages)) {
                if let folder = shelf.folder {
                    DetailRow(
                        title: folder,
                        detail: shelf.readable
                            ? pages.ties_notes_count(shelf.notes) : pages.ties_notes_unreadable,
                        wrong: !shelf.readable
                    ) {
                        PillButton(text: pages.ties_notes_remove, height: 44) { change([.setNotesFolder(nil)]) }
                    }
                } else {
                    Note(pages.ties_notes_help)
                    if !shelf.found.isEmpty { Heading(pages.ties_notes_found) }
                    ForEach(shelf.found, id: \.self) { folder in
                        let name = folder.split { $0 == "/" || $0 == "\\" }.last.map(String.init) ?? folder
                        DetailRow(title: name, detail: folder) {
                            PillButton(text: pages.ties_notes_use, height: 44) { change([.setNotesFolder(folder)]) }
                                .accessibilityLabel("\(pages.ties_notes_use): \(folder)")
                        }
                    }
                }
            }
        }
    }
}
