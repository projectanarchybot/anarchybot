// Making a bot. Every one is the person's: nothing is filled in or chosen beforehand.
import AnarchyShared
import SwiftUI

struct NewBot: View {
    @Environment(\.words) private var words
    @Environment(\.dismiss) private var dismiss
    let graph: Graph
    @State private var name = ""
    @State private var does = ""
    @State private var shape = ""
    @State private var color = ""
    @State private var sending = false
    @State private var failed = ""

    var body: some View {
        VStack(spacing: 0) {
            Header(title: words.form_newAgent)
            ScrollView {
                VStack(alignment: .leading, spacing: 12) {
                    said(words.form_name)
                    PillField(hint: words.form_name, text: $name).accessibilityIdentifier("botName")
                    said(words.form_does)
                    PillField(hint: words.form_does, text: $does, lines: 4).accessibilityIdentifier("botDoes")
                    said(words.form_shape)
                    shapes
                    said(words.form_color)
                    colors
                    Failure(text: failed)
                    PillButton(text: words.createBot, fill: .strong, height: 52, wide: true, action: create)
                        .disabled(!ready)
                        .accessibilityIdentifier("createBot")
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

    private var shapes: some View {
        Flow {
            ForEach(words.form_shapes.pairs, id: \.key) { key, label in
                Button {
                    shape = key
                } label: {
                    BotFace(shape: key, tone: color.isEmpty ? Tint.muted : tone(color), size: 40)
                        .frame(width: 56, height: 56)
                        .background(Tint.panel, in: RoundedRectangle(cornerRadius: 14))
                        .overlay(
                            RoundedRectangle(cornerRadius: 14)
                                .strokeBorder(shape == key ? Tint.blue : Tint.line, lineWidth: 2))
                }
                .buttonStyle(.plain)
                .accessibilityLabel(label)
                .accessibilityAddTraits(shape == key ? .isSelected : [])
                .accessibilityIdentifier("shape-\(key)")
            }
        }
    }

    private var colors: some View {
        Flow {
            ForEach(words.form_colors.pairs, id: \.key) { key, label in
                Button {
                    color = key
                } label: {
                    Circle()
                        .fill(tone(key))
                        .frame(width: 36, height: 36)
                        .frame(width: 48, height: 48)
                        .overlay(Circle().strokeBorder(color == key ? Tint.ink : .clear, lineWidth: 2))
                        .contentShape(Circle())
                }
                .buttonStyle(.plain)
                .accessibilityLabel(label)
                .accessibilityAddTraits(color == key ? .isSelected : [])
                .accessibilityIdentifier("color-\(key)")
            }
        }
    }

    private func create() {
        guard let session = graph.session else { return }
        sending = true
        failed = ""
        let trimmed = { (text: String) in text.trimmingCharacters(in: .whitespacesAndNewlines) }
        let (name, does, shape, color) = (trimmed(name), trimmed(does), shape, color)
        Task {
            let reason = await session.addBot(name: name, does: does, shape: shape, color: color)
            sending = false
            if let reason {
                failed = words.refusal[reason] ?? reason
            } else {
                dismiss()
            }
        }
    }
}
