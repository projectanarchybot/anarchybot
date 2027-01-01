// The shape and the colour of a bot, chosen when it is made and on its page.
import AnarchyShared
import SwiftUI

struct LookPicker: View {
    @Environment(\.words) var words
    @Binding var shape: String
    @Binding var color: String

    var body: some View {
        Note(words.form_shape)
        shapes
        Note(words.form_color)
        colors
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
}
