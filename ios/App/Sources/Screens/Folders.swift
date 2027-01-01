// The conversations one folder keeps (web/src/folders/FolderPage.svelte), and how a folder shows in the list.
import AnarchyShared
import SwiftUI

struct FolderScreen: View {
    @Environment(\.words) private var words
    @Environment(\.dismiss) private var dismiss
    let graph: Graph
    let way: Way
    let folderId: String
    @State private var choosing = false
    @State private var renaming = false
    @State private var removing = false

    var body: some View {
        let team = graph.team
        let folder = team.workspace?.folders.first { $0.id == folderId }
        let inside = team.workspace?.conversations.filter { $0.folderId == folderId } ?? []
        VStack(spacing: 0) {
            Header(title: folder?.name ?? "") {
                if let folder, !team.watches {
                    IconButton(art: Icons.ellipsis, label: words.folders_more(folder.name), size: 44) {
                        choosing = true
                    }
                }
            }
            Listing(graph: graph, spacing: 12) {
                if inside.isEmpty { Text(words.folders_empty).letters().foregroundStyle(Tint.muted) }
                ForEach(inside) { one in
                    ConversationCard(team: team, conversation: one) { way.go(.chat(one.id, one.agentIds)) }
                }
            }
        }
        // Removed here or elsewhere: there is nothing to show.
        .onChange(of: team.workspace != nil && folder == nil, initial: true) { _, gone in
            if gone { dismiss() }
        }
        .sheet(isPresented: $choosing) {
            ChoiceSheet(
                title: folder?.name ?? "",
                choices: [
                    Choice(name: words.folders_rename) { renaming = true },
                    Choice(name: words.folders_remove, danger: true) { removing = true },
                ])
        }
        .sheet(isPresented: $renaming) {
            NameSheet(title: words.folders_rename, name: folder?.name ?? "") { name in
                guard let folder else { return }
                graph.tell { $0.write(.putFolder(folder.projectId, folder.id, name: name)) }
            }
        }
        .sheet(isPresented: $removing) {
            Confirm(
                title: words.folders_removeTitle(folder?.name ?? ""), text: words.folders_removeText,
                confirm: words.folders_remove
            ) {
                let id = folderId
                graph.tell { $0.write(.removeFolder(id)) }
            }
        }
    }
}

/// A folder of conversations, before the loose ones.
struct FolderCard: View {
    @Environment(\.words) private var words
    @Environment(\.tones) private var tones
    let folder: Folder
    let inside: [ConversationSummary]
    let open: () -> Void

    var body: some View {
        let waits = inside.contains { $0.waiting > 0 }
        Button(action: open) {
            HStack(spacing: 12) {
                Icon(art: Icons.folder, ink: tones.muted, size: 36)
                Text(folder.name).letters(Letters.s15, .semibold).lineLimit(1)
                    .frame(maxWidth: .infinity, alignment: .leading)
                if waits { Circle().fill(Tint.orange).frame(width: 8, height: 8).accessibilityHidden(true) }
                Text(String(inside.count)).letters(Letters.s13).foregroundStyle(tones.muted)
                Icon(art: Icons.chevronRight, ink: tones.muted, size: 18)
            }
            .padding(.horizontal, 14)
            .frame(minHeight: 64)
            .boxed(radius: 22, fill: tones.panel, edge: tones.line)
            .contentShape(Rectangle())
        }
        .buttonStyle(.plain)
        .accessibilityValue(waits ? words.waitingForYou : "")
        .padding(.top, 4)
    }
}

/// A conversation in a list of a phone, as web/src/folders/ConversationCard.svelte.
private struct ConversationCard: View {
    @Environment(\.words) private var words
    let team: TeamState
    let conversation: ConversationSummary
    let open: () -> Void

    var body: some View {
        Button(action: open) {
            HStack(spacing: 12) {
                BotStack(bots: conversation.agentIds.map { team.agent($0) }, size: 34)
                VStack(alignment: .leading, spacing: 2) {
                    Text(conversation.title).letters(Letters.s15, .semibold).lineLimit(1)
                    Text(conversation.latest).letters(Letters.s13).foregroundStyle(Tint.muted).lineLimit(1)
                }
                .frame(maxWidth: .infinity, alignment: .leading)
                if conversation.waiting > 0 {
                    Count(number: conversation.waiting)
                        .accessibilityLabel("\(conversation.waiting) \(words.waitingForYou)")
                }
            }
            .padding(.horizontal, 14)
            .padding(.vertical, 8)
            .frame(minHeight: 76)
            .boxed(radius: 22)
            .contentShape(Rectangle())
        }
        .buttonStyle(.plain)
    }
}
