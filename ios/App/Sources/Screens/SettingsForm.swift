// What the forms of the settings share: a sheet that closes once the server has what was written, the bots
// that may use what is kept, and a line with what is done with it.
import AnarchyShared
import SwiftUI

/// It keeps what was typed where the server refuses it, with why.
struct AskingForm<Content: View>: View {
    @Environment(\.words) private var words
    @Environment(\.dismiss) private var dismiss
    let graph: Graph
    let title: String
    let submit: String
    var ready = true
    /// Called once the server has it.
    let kept: @MainActor () -> Void
    /// What is sent, one after the other.
    let commands: @MainActor () -> [Command]
    /// How one is sent, which gives why it was not taken, where the reply says more than that.
    var sent: (@MainActor (Command) async -> String)?
    /// Whether the sheet closes once the server has it.
    var closes = true
    @ViewBuilder let content: (_ send: @escaping @MainActor ([Command]) -> Void) -> Content
    @State var failed = ""
    @State var sending = false

    var body: some View {
        SheetBox(title: title) {
            Failure(text: failed)
            content(send)
        } foot: {
            VStack(spacing: 8) {
                Submit(text: submit) { send(commands()) }
                    .disabled(!ready || sending || graph.team.link != .online)
                    .accessibilityIdentifier("keep")
                PillButton(text: words.cancel, fill: .quiet, wide: true) { dismiss() }
            }
            .padding(.top, 8)
        }
        // A sheet stands over the veil of the screen: it has its own.
        .veiled()
    }

    private func send(_ all: [Command]) {
        guard !sending, !all.isEmpty else { return }
        sending = true
        failed = ""
        Task {
            for command in all {
                let why: String
                if let sent { why = await sent(command) } else { why = await graph.refused(command) }
                if !why.isEmpty {
                    failed = why
                    break
                }
            }
            sending = false
            guard failed.isEmpty else { return }
            kept()
            if closes { dismiss() }
        }
    }
}

/// Which bots may use something that is kept.
struct WhoUses: View {
    let graph: Graph
    let title: String
    @Binding var chosen: [String]

    var body: some View {
        FieldLabel(title)
        ForEach(graph.team.bots) { bot in
            CheckLine(name: bot.name, on: chosen.contains(bot.id)) { on in
                chosen.removeAll { $0 == bot.id }
                if on { chosen.append(bot.id) }
            } lead: {
                BotFace(shape: bot.shape, tone: tone(bot.color), size: 28).accessibilityHidden(true)
            }
        }
    }
}

extension Graph {
    /// The names of these bots, as one says them.
    func botNames(_ ids: [String]) -> String {
        words.listed(team.bots.filter { ids.contains($0.id) }.map(\.name))
    }
}

/// One thing kept, with what is done with it in the button at the end.
struct KeptLine: View {
    let art: Art
    let tone: String
    let title: String
    let detail: String
    let menu: String
    let choices: [Choice]
    @State var open = false

    var body: some View {
        DetailRow(title: title, detail: detail) {
            Tile(art: art, tone: tone)
        } end: {
            IconButton(art: Icons.ellipsis, label: menu, size: 44) { open = true }
        }
        .sheet(isPresented: $open) { ChoiceSheet(title: title, choices: choices) }
    }
}
