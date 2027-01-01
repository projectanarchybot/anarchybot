// Making a bot. Every one is the person's: nothing is filled in or chosen beforehand.
import AnarchyShared
import SwiftUI

struct NewBot: View {
    @Environment(\.words) var words
    @Environment(\.dismiss) var dismiss
    let graph: Graph
    let way: Way
    @State var name = ""
    @State var does = ""
    @State var shape = ""
    @State var color = ""
    @State var sending = false
    @State var failed = ""

    var body: some View {
        VStack(spacing: 0) {
            Header(title: words.form_newAgent)
            ScrollView {
                VStack(alignment: .leading, spacing: 12) {
                    said(words.form_name)
                    PillField(hint: words.form_name, text: $name).accessibilityIdentifier("botName")
                    said(words.form_does)
                    PillField(hint: words.form_does, text: $does, lines: 4).accessibilityIdentifier("botDoes")
                    LookPicker(shape: $shape, color: $color)
                    Failure(text: failed)
                    PillButton(text: words.createBot, fill: .strong, height: 52, wide: true, action: create)
                        .disabled(!ready)
                        .accessibilityIdentifier("createBot")
                    if !graph.team.watches { FromFile(graph: graph, way: way) }
                }
                .padding(16)
            }
            .scrollDismissesKeyboard(.interactively)
        }
    }

    private var ready: Bool {
        let written = [name, does].allSatisfy { !$0.allSatisfy(\.isWhitespace) }
        return written && !shape.isEmpty && !color.isEmpty && !sending && graph.team.workspace != nil
    }

    private func said(_ text: String) -> some View {
        Text(text).letters(Letters.s13).foregroundStyle(Tint.muted)
    }

    private func create() {
        guard let session = graph.session else { return }
        sending = true
        failed = ""
        let trimmed = { (text: String) in text.trimmingCharacters(in: .whitespacesAndNewlines) }
        let (named, told) = (trimmed(name), trimmed(does))
        Task {
            let reason = await session.addBot(name: named, does: told, shape: shape, color: color)
            sending = false
            if let reason {
                failed = words.refusal[reason] ?? reason
            } else {
                dismiss()
            }
        }
    }
}
