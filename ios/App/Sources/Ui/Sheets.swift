// What rises from the foot of the screen: forms, the choices of a line and the question before something that
// cannot be taken back, as web/src/ui/Modal.svelte on a phone.
import AnarchyShared
import SwiftUI

/// The longest a name may be.
let titleMost = 200

/// A sheet as tall as what it holds, which scrolls when the screen is not enough.
struct SheetBox<Content: View, Foot: View>: View {
    var title = ""
    @ViewBuilder let content: Content
    /// What does the thing the sheet is for: it stays in view under what scrolls, over the keys too, as in
    /// web/src/ui/Dialog.svelte.
    @ViewBuilder let foot: Foot
    @State var height = 400.0
    @State var under = 0.0

    var body: some View {
        footed
            .foregroundStyle(Tint.ink)
            .presentationDetents([.height(height + under)])
            .presentationCornerRadius(40)
            .presentationBackground(Tint.panel)
            .presentationDragIndicator(.hidden)
    }

    /// A sheet with no foot must not be given an inset: its empty view, painted, took the whole screen.
    @ViewBuilder private var footed: some View {
        if Foot.self == EmptyView.self {
            scrolling
        } else {
            scrolling.safeAreaInset(edge: .bottom, spacing: 0) {
                foot
                    .padding(.horizontal, 20)
                    .padding(.bottom, 20)
                    .background(Tint.panel)
                    .onGeometryChange(for: Double.self, of: { $0.size.height }) { under = $0 }
            }
        }
    }

    private var scrolling: some View {
        ScrollView {
            VStack(alignment: .leading, spacing: 12) {
                if !title.isEmpty { Title(title, size: Letters.s18) }
                content
            }
            .padding(20)
            .frame(maxWidth: .infinity, alignment: .leading)
            .onGeometryChange(for: Double.self, of: { $0.size.height }) { height = $0 }
        }
        .scrollBounceBehavior(.basedOnSize)
        .scrollDismissesKeyboard(.interactively)
    }
}

extension SheetBox where Foot == EmptyView {
    init(title: String = "", @ViewBuilder content: () -> Content) {
        self.init(title: title, content: content) { EmptyView() }
    }
}

/// What a field of a form is called.
struct FieldLabel: View {
    let text: String

    init(_ text: String) {
        self.text = text
    }

    var body: some View {
        Text(text).letters(Letters.s13).foregroundStyle(Tint.muted).accessibilityAddTraits(.isHeader)
    }
}

/// The one way out that does what the sheet is for, the whole width.
struct Submit: View {
    let text: String
    let action: () -> Void

    var body: some View {
        PillButton(text: text, fill: .strong, height: 52, wide: true, action: action)
    }
}

/// One of a few, with what is drawn beside its name.
struct OptionRow<Lead: View>: View {
    let text: String
    let on: Bool
    /// What stands under the name.
    var detail = ""
    let choose: () -> Void
    @ViewBuilder var lead: Lead

    var body: some View {
        Button(action: choose) {
            HStack(spacing: 12) {
                Circle()
                    .strokeBorder(on ? Tint.blue : Tint.outline, lineWidth: 2)
                    .overlay { if on { Circle().fill(Tint.blue).padding(5) } }
                    .frame(width: 20, height: 20)
                lead
                VStack(alignment: .leading, spacing: 2) {
                    Text(text).letters().lineLimit(2)
                    if !detail.isEmpty { Text(detail).letters(Letters.s13).foregroundStyle(Tint.muted) }
                }
                .frame(maxWidth: .infinity, alignment: .leading)
            }
            .frame(minHeight: 48)
            .contentShape(Rectangle())
        }
        .buttonStyle(.plain)
        .accessibilityAddTraits(on ? .isSelected : [])
    }
}

extension OptionRow where Lead == EmptyView {
    init(text: String, on: Bool, detail: String = "", choose: @escaping () -> Void) {
        self.init(text: text, on: on, detail: detail, choose: choose) { EmptyView() }
    }
}

/// One thing that can be done with a line of a list.
struct Choice: Identifiable {
    let name: String
    /// Takes something away.
    var danger = false
    let chosen: () -> Void

    var id: String { name }
}

/// What can be done with one line of a list.
struct ChoiceSheet: View {
    @Environment(\.dismiss) var dismiss
    let title: String
    let choices: [Choice]

    var body: some View {
        SheetBox {
            Text(title).letters(Letters.s13).foregroundStyle(Tint.muted).lineLimit(2).padding(.horizontal, 14)
            ForEach(choices) { choice in
                Button {
                    dismiss()
                    choice.chosen()
                } label: {
                    Text(choice.name)
                        .letters(Letters.s16, .medium)
                        .foregroundStyle(choice.danger ? Tint.redInk : Tint.ink)
                        .padding(.horizontal, 14)
                        .frame(maxWidth: .infinity, minHeight: 52, alignment: .leading)
                        .contentShape(RoundedRectangle(cornerRadius: 16))
                }
                .buttonStyle(.plain)
            }
        }
    }
}

/// Asks before something that cannot be taken back.
struct Confirm: View {
    @Environment(\.words) var words
    @Environment(\.dismiss) var dismiss
    let title: String
    let text: String
    let confirm: String
    let action: () -> Void

    var body: some View {
        SheetBox {
            Icon(art: Icons.trash, ink: Tint.red, size: 44)
            Title(title, size: Letters.s18)
            Text(text).letters().foregroundStyle(Tint.muted)
            Button {
                dismiss()
                action()
            } label: {
                Text(confirm)
                    .letters(Letters.s15, .medium)
                    .multilineTextAlignment(.center)
                    .foregroundStyle(.white)
                    .padding(.horizontal, 18)
                    .padding(.vertical, 8)
                    .frame(maxWidth: .infinity, minHeight: 48)
                    .background(Tint.red, in: Capsule())
                    .contentShape(Capsule())
            }
            .buttonStyle(.plain)
            .accessibilityIdentifier("confirm")
            PillButton(text: words.cancel, fill: .quiet, wide: true) { dismiss() }
        }
    }
}

/// A day or an hour, chosen with the picker of the system; one that may be left out has a way to clear it.
struct DayField: View {
    @Environment(\.words) var words
    let label: String
    /// `YYYY-MM-DD`, or `HH:MM` for an hour; nothing when none is chosen.
    @Binding var value: String
    var hour = false
    var clearable = false

    var body: some View {
        FieldLabel(label)
        HStack(spacing: 8) {
            if value.isEmpty {
                PillButton(text: label, wide: true) { value = written(starting) }
            } else {
                DatePicker(
                    label, selection: chosen, displayedComponents: hour ? [.hourAndMinute] : [.date]
                )
                .labelsHidden()
                .frame(maxWidth: .infinity, minHeight: 48, alignment: .leading)
                if clearable {
                    PillButton(text: words.remove, fill: .quiet) { value = "" }
                }
            }
        }
    }

    /// The next full hour, or today.
    private var starting: Date {
        let now = Date()
        guard hour else { return now }
        let next = Calendar.current.date(byAdding: .hour, value: 1, to: now) ?? now
        return Calendar.current.date(bySetting: .minute, value: 0, of: next) ?? next
    }

    private func written(_ date: Date) -> String {
        guard hour else { return Days.text(date) }
        let parts = Calendar.current.dateComponents([.hour, .minute], from: date)
        return String(format: "%02d:%02d", parts.hour ?? 0, parts.minute ?? 0)
    }

    private var chosen: Binding<Date> {
        Binding(
            get: {
                let day = hour ? Days.text(Date()) : value
                let at = hour ? Days.moment(day, value) : nil
                return at.map { Date(timeIntervalSince1970: Double($0) / 1000) } ?? Days.date(day) ?? Date()
            },
            set: { value = written($0) })
    }
}
