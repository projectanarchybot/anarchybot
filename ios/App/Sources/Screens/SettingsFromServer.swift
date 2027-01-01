// A part of the settings that the server answers: asked when it shows and when the network is back, and asked
// again after each change, so that what is on screen is what the server kept.
import AnarchyShared
import SwiftUI

struct FromServer<Answer: Decodable & Sendable, Content: View>: View {
    @Environment(\.words) var words
    let graph: Graph
    let answers: Answer.Type
    let command: Command
    /// Where the answer comes in the reply.
    let field: String
    /// What an answer with nothing in it means, where the server may say nothing.
    var nothing: Answer?
    @ViewBuilder let content: (Answer, @escaping @MainActor ([Command]) -> Void) -> Content
    @State var answer: Answer?
    @State var failed = ""
    /// The server answered and it could not be read: an older server, or a refusal.
    @State var lost = false
    @State var busy = false

    private var online: Bool { graph.team.link == .online }

    var body: some View {
        VStack(alignment: .leading, spacing: 8) {
            if let answer {
                content(answer, change).disabled(busy || !online)
                Failure(text: failed)
            } else if lost {
                Failure(text: [words.app_settingsNotLoaded, failed].filter { !$0.isEmpty }.joined(separator: " "))
                PillButton(text: words.app_version_again, height: 44) { Task { await load() } }
            } else if online {
                ProgressView().frame(maxWidth: .infinity, minHeight: 48)
            }
        }
        .task(id: online) { if online { await load() } }
    }

    private func load() async {
        guard let session = graph.session else { return }
        lost = false
        let (found, reason): (Answer?, String?) = await session.told(command, field)
        if let found = found ?? (reason == nil ? nothing : nil) {
            answer = found
        } else if answer == nil {
            failed = words.refused(reason)
            lost = true
        }
    }

    /// One after the other, and no second change while the first is on its way.
    private func change(_ commands: [Command]) {
        guard !busy, let session = graph.session else { return }
        busy = true
        failed = ""
        Task {
            for command in commands {
                if let reason = await session.refusal(command) {
                    failed = words.refused(reason)
                    break
                }
            }
            await load()
            busy = false
        }
    }
}
