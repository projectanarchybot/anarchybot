// A conversation about to begin: what to ask, with whom, where to keep it and what goes attached
// (web/src/NewConversation.svelte).
import AnarchyShared
import SwiftUI

struct NewTalk: View {
    @Environment(\.words) private var words
    let graph: Graph
    let way: Way
    @State private var text = ""
    @State private var picked: [String]?
    @State private var folderId: String?
    @State private var files: [Attached] = []
    @State private var adding = false
    @State private var keeping = false
    @State private var attaching = false

    var body: some View {
        let team = graph.team
        let bots = team.bots
        // As the web: who was in the latest conversation, or else the first bot of the person.
        let present = { (id: String) in bots.contains { $0.id == id } }
        let latest = (team.workspace?.conversations.first?.agentIds ?? []).filter(present)
        let chosen = (picked ?? (latest.isEmpty ? bots.prefix(1).map(\.id) : latest))
            .filter(present)
        let folders = team.workspace?.folders ?? []
        VStack(spacing: 0) {
            Header(title: words.newConversation)
            Listing(graph: graph) {
                PillField(hint: words.emptyPlaceholder, text: $text, lines: 6).accessibilityIdentifier("newText")
                if let groups = team.workspace?.groups, !groups.isEmpty {
                    Flow {
                        ForEach(groups) { group in
                            let on = Set(group.agentIds) == Set(chosen)
                            PillButton(text: group.name, fill: on ? .strong : .outline, height: 44) {
                                picked = group.agentIds
                            }
                        }
                    }
                }
                row(Icons.users, words.agents) {
                    ForEach(chosen, id: \.self) { id in
                        let bot = team.agent(id)
                        Button {
                            picked = chosen.filter { $0 != id }
                        } label: {
                            BotFace(shape: bot.shape, tone: tone(bot.color), size: 40).frame(width: 48, height: 48)
                        }
                        .buttonStyle(.plain)
                        .accessibilityLabel(words.takeOut(bot.name))
                    }
                    if bots.isEmpty {
                        PillButton(text: words.createBot, height: 44) { way.go(.newBot) }
                    } else {
                        IconButton(art: Icons.plus, label: words.addAgent) { adding = true }
                    }
                }
                if !folders.isEmpty {
                    row(Icons.folderPlus, words.folders_keepIn) {
                        let name = folders.first { $0.id == folderId }?.name ?? words.folders_none
                        PillButton(text: name, height: 44) { keeping = true }
                    }
                }
                row(Icons.paperclip, words.attachments) {
                    ForEach(files, id: \.file) { file in
                        PillButton(text: "\(file.name) ×", height: 44) { files.removeAll { $0.file == file.file } }
                    }
                    PillButton(text: words.choose, height: 44) { attaching.toggle() }
                        .accessibilityIdentifier("chooseFiles")
                }
                if attaching {
                    AttachMenu(attach: { files += $0 }) { attaching = false }
                }
                Submit(text: words.start) { start(chosen) }
                    .disabled(text.allSatisfy(\.isWhitespace) || chosen.isEmpty)
                    .accessibilityIdentifier("start")
            }
        }
        .sheet(isPresented: $adding) {
            let others = bots.filter { !chosen.contains($0.id) }.map { bot in
                Choice(name: bot.name) { picked = chosen + [bot.id] }
            }
            ChoiceSheet(
                title: words.addAgent, choices: others + [Choice(name: "\(words.createBot)…") { way.go(.newBot) }])
        }
        .sheet(isPresented: $keeping) {
            SheetBox(title: words.folders_keepIn) {
                FolderOptions(folders: folders, chosen: folderId) {
                    folderId = $0
                    keeping = false
                }
            }
        }
    }

    private func start(_ chosen: [String]) {
        let id = newId()
        let asked = text.trimmingCharacters(in: .whitespacesAndNewlines)
        let folder = folderId
        let sent = files.map(\.named)
        graph.tell { $0.create(chosen, asked, conversationId: id, folderId: folder, files: sent) }
        // The conversation takes the place of this screen: going back does not return to a sent form.
        way.path[way.path.count - 1] = .chat(id, chosen)
    }

    /// A row of the form: what it is on the left, what was chosen beside it.
    private func row(_ art: Art, _ label: String, @ViewBuilder content: () -> some View) -> some View {
        HStack(alignment: .top, spacing: 8) {
            HStack(spacing: 8) {
                Icon(art: art, ink: Tint.muted, size: 20)
                Text(label).letters(Letters.s14).foregroundStyle(Tint.muted).lineLimit(2)
            }
            .frame(width: 104, alignment: .leading)
            .frame(minHeight: 52)
            Flow { content() }
                .frame(maxWidth: .infinity, alignment: .leading)
        }
    }
}
