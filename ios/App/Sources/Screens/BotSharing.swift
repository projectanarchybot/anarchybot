// Taking a bot elsewhere (web/src/sharing/TakeAlong.svelte and TakeTeam.svelte): a copy here, or a file sent by
// the share sheet of the phone. What never goes along is said.
import AnarchyShared
import SwiftUI
import UIKit

/// As many bots as one file brings back.
private let mostBots = 20

/// A line with a lock: what is never taken or given.
struct LockNote: View {
    let text: String

    var body: some View {
        HStack(alignment: .top, spacing: 12) {
            Icon(art: Icons.lock, ink: Tint.muted, size: 18)
            Note(text)
        }
        .accessibilityElement(children: .combine)
    }
}

/// A line that is taken or not, the whole of it to touch.
struct CheckLine<Lead: View>: View {
    let name: String
    let on: Bool
    /// What stands under the name.
    var detail = ""
    var turn: ((Bool) -> Void)?
    @ViewBuilder var lead: Lead

    var body: some View {
        Button {
            turn?(!on)
        } label: {
            HStack(spacing: 12) {
                RoundedRectangle(cornerRadius: 6)
                    .fill(on ? Tint.strong : .clear)
                    .overlay { RoundedRectangle(cornerRadius: 6).strokeBorder(on ? Tint.strong : Tint.outline) }
                    .overlay { if on { Icon(art: Icons.check, ink: Tint.onStrong, size: 14) } }
                    .frame(width: 22, height: 22)
                lead
                VStack(alignment: .leading, spacing: 2) {
                    Text(name).letters().lineLimit(2)
                    if !detail.isEmpty { Note(detail) }
                }
                .frame(maxWidth: .infinity, alignment: .leading)
            }
            .frame(minHeight: 48)
            .contentShape(Rectangle())
        }
        .buttonStyle(.plain)
        .disabled(turn == nil)
        .accessibilityAddTraits(on ? .isSelected : [])
    }
}

extension CheckLine where Lead == EmptyView {
    init(name: String, on: Bool, detail: String = "", turn: ((Bool) -> Void)? = nil) {
        self.init(name: name, on: on, detail: detail, turn: turn) { EmptyView() }
    }
}

/// A file on its way out.
struct Outgoing: Identifiable {
    let file: URL

    var id: URL { file }
}

/// What the system offers to send a file with.
private struct SystemShare: UIViewControllerRepresentable {
    let file: URL

    func makeUIViewController(context _: Context) -> UIActivityViewController {
        UIActivityViewController(activityItems: [file], applicationActivities: nil)
    }

    func updateUIViewController(_: UIActivityViewController, context _: Context) {}
}

extension Graph {
    /// Asks the server for a file of bots: what came, or why none did.
    fileprivate func botFile(_ command: Command) async -> (BotDownload?, String?) {
        guard let session else { return (nil, "offline") }
        return await session.told(command, "botDownload")
    }

    /// The file of bots written to be handed out, under the name it is to have.
    fileprivate func handed(
        _ command: Command, named: (BotDownload) -> String
    ) async -> (Outgoing?, String?) {
        let (found, reason) = await botFile(command)
        return (found.flatMap { outgoing($0.text, named: named($0)) }, reason)
    }
}

/// Writes the file to be handed out. Only the last one stays.
private func outgoing(_ text: String, named name: String) -> Outgoing? {
    let folder = URL.temporaryDirectory.appending(path: "handed", directoryHint: .isDirectory)
    try? FileManager.default.removeItem(at: folder)
    try? FileManager.default.createDirectory(at: folder, withIntermediateDirectories: true)
    let file = folder.appending(path: name)
    return (try? Data(text.utf8).write(to: file)) == nil ? nil : Outgoing(file: file)
}

/// A copy of one bot, here or as a file, with what goes along chosen.
struct CopySheet: View {
    @Environment(\.words) var words
    @Environment(\.pages) var pages
    @Environment(\.dismiss) var dismiss
    let graph: Graph
    let bot: Agent
    let made: (String) -> Void
    @State var has: BotDownload?
    @State var skills = true
    @State var tasks = true
    @State var out: Outgoing?
    @State var busy = false
    @State var failed = ""

    private var knows: Bool { skills && (has?.skills ?? 0) > 0 }
    private var does: Bool { tasks && (has?.tasks ?? 0) > 0 }

    var body: some View {
        SheetBox(title: pages.sharing_alongTitle(bot.name)) {
            CheckLine(name: pages.sharing_face, on: true)
            CheckLine(
                name: pages.sharing_knows, on: knows, detail: has.map { pages.sharing_learned($0.skills) } ?? "",
                turn: (has?.skills ?? 0) > 0 ? { skills = $0 } : nil)
            CheckLine(
                name: pages.sharing_tasks, on: does,
                detail: has.map { pages.sharing_arriveOffCount($0.tasks) } ?? "",
                turn: (has?.tasks ?? 0) > 0 ? { tasks = $0 } : nil)
            LockNote(text: pages.sharing_never)
            Failure(text: failed)
        } foot: {
            VStack(spacing: 8) {
                Submit(text: pages.sharing_download, action: download)
                PillButton(text: pages.sharing_duplicate, wide: true, action: duplicate)
            }
            .disabled(has == nil || busy)
        }
        .task {
            let (found, reason) = await graph.botFile(.botFile([bot.id]))
            has = found
            failed = words.refused(reason)
        }
        .sheet(item: $out) {
            dismiss()
        } content: {
            SystemShare(file: $0.file)
        }
    }

    private func download() {
        busy = true
        failed = ""
        Task {
            let (file, reason) = await graph.handed(.botFile([bot.id], skills: knows, tasks: does)) {
                botFileName($0.name, fallback: "bot")
            }
            (out, failed, busy) = (file, words.refused(reason), false)
        }
    }

    private func duplicate() {
        guard let session = graph.session else { return }
        busy = true
        failed = ""
        let copy = newId()
        Task {
            let reason = await session.refusal(.duplicateBot(bot.id, newId: copy, skills: knows, tasks: does))
            busy = false
            failed = words.refused(reason)
            if reason == nil {
                dismiss()
                made(copy)
            }
        }
    }
}

/// The whole team in one file: all go at first, and past the most one file takes the rest wait.
struct TeamSheet: View {
    @Environment(\.words) var words
    @Environment(\.pages) var pages
    @Environment(\.dismiss) var dismiss
    let graph: Graph
    let team: [Agent]
    @State var left: Set<String>
    @State var out: Outgoing?
    @State var busy = false
    @State var failed = ""

    init(graph: Graph, team: [Agent]) {
        self.graph = graph
        self.team = team
        _left = State(initialValue: Set(team.dropFirst(mostBots).map(\.id)))
    }

    private var going: [String] { team.map(\.id).filter { !left.contains($0) } }

    var body: some View {
        SheetBox(title: pages.sharing_teamTitle) {
            ForEach(team) { bot in
                let on = !left.contains(bot.id)
                CheckLine(
                    name: bot.name, on: on, detail: graph.team.advanced ? bot.role : "",
                    turn: on || going.count < mostBots ? { turn(bot.id, $0) } : nil
                ) {
                    BotFace(shape: bot.shape, tone: tone(bot.color), size: 36)
                }
            }
            LockNote(text: pages.sharing_teamNever)
            Failure(text: failed)
        } foot: {
            VStack(spacing: 8) {
                Submit(text: pages.sharing_downloadBots(going.count), action: download)
                    .disabled(going.isEmpty || busy)
                PillButton(text: words.cancel, fill: .quiet, wide: true) { dismiss() }
            }
        }
        .sheet(item: $out) {
            dismiss()
        } content: {
            SystemShare(file: $0.file)
        }
    }

    private func turn(_ id: String, _ taken: Bool) {
        if taken {
            left.remove(id)
        } else {
            left.insert(id)
        }
    }

    private func download() {
        busy = true
        failed = ""
        Task {
            let name = botFileName(pages.sharing_teamFile, fallback: "bots")
            let (file, reason) = await graph.handed(.botFile(going)) { _ in name }
            (out, failed, busy) = (file, words.refused(reason), false)
        }
    }
}
