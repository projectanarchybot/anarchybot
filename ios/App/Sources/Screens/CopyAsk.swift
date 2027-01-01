// The request of another server of the account for the backup kept on this one, on every screen of the owner.
import AnarchyShared
import SwiftUI

struct CopyAsk: ViewModifier {
    let graph: Graph

    @Environment(\.scenePhase) var phase
    /// Closed without an answer, the other server goes on waiting: coming back to the app asks again.
    @State var left: String?

    private var asked: CopyAsked? {
        guard graph.team.owns, let asked = graph.team.workspace?.anywhere?.copyAsked, asked.id != left else {
            return nil
        }
        return asked
    }

    func body(content: Content) -> some View {
        let shown = asked
        content
            .sheet(item: Binding(get: { shown }, set: { if $0 == nil { left = shown?.id } })) {
                CopyAskSheet(graph: graph, asked: $0)
            }
            .onChange(of: phase) { if phase == .background { left = nil } }
    }
}

private struct CopyAskSheet: View {
    @Environment(\.words) var words
    @Environment(\.pages) var pages
    let graph: Graph
    let asked: CopyAsked
    @State var failure = ""
    @State var sent = false

    var body: some View {
        SheetBox(title: pages.restore_askTitle) {
            Note(pages.restore_askText(asked.label))
            Note(pages.restore_replaces(asked.label, asked.replaces))
            Failure(text: failure)
        } foot: {
            HStack(spacing: 8) {
                PillButton(text: pages.restore_no, fill: .quiet, wide: true) { answer(false) }
                PillButton(text: pages.restore_yes, fill: .strong, wide: true) { answer(true) }
                    .accessibilityIdentifier("copyAskYes")
            }
            .disabled(sent)
        }
    }

    /// The request leaves the workspace once the answer is taken, and the sheet with it.
    private func answer(_ yes: Bool) {
        guard let session = graph.session else { return }
        sent = true
        failure = ""
        Task {
            let reason = await session.refusal(.answerCopyAsk(asked.id, yes: yes))
            failure = words.refused(reason)
            sent = reason == nil
        }
    }
}
