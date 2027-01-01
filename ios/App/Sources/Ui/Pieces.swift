// The pieces every screen is made of, with the measures the web gives them on a phone (web/src/ui).
import AnarchyShared
import SwiftUI
import UIKit

/// The title of a screen or of a part of it, which VoiceOver jumps between.
struct Title: View {
    let text: String
    var size = Letters.s28

    init(_ text: String, size: LetterSize = Letters.s28) {
        self.text = text
        self.size = size
    }

    var body: some View {
        Text(text).letters(size, .semibold).accessibilityAddTraits(.isHeader)
    }
}

enum Fill {
    case outline, strong, quiet
    /// White, on what is black in both themes.
    case light
    /// What ends something for everyone.
    case danger
}

/// The words on the white of what is black in both themes.
let inkOnLight = Color(hex: 0x101214)

/// As web/src/ui/Button.svelte: a pill, never smaller than the finger.
struct PillButton: View {
    let text: String
    var fill = Fill.outline
    var height = 48.0
    /// Fills the width given.
    var wide = false
    let action: () -> Void

    @Environment(\.isEnabled) var enabled

    var body: some View {
        Button(action: action) {
            Text(text)
                .letters(Letters.s15, .medium)
                .multilineTextAlignment(.center)
                .foregroundStyle(ink)
                .padding(.horizontal, 18)
                .padding(.vertical, 8)
                .frame(maxWidth: wide ? .infinity : nil, minHeight: height)
                .background(back, in: Capsule())
                .overlay { if fill == .outline { Capsule().strokeBorder(Tint.line) } }
                .contentShape(Capsule())
        }
        .buttonStyle(.plain)
        .opacity(enabled ? 1 : 0.6)
    }

    private var back: Color {
        switch fill {
        case .strong: Tint.strong
        case .outline: Tint.panel
        case .quiet: .clear
        case .light: .white
        case .danger: Tint.redSoft
        }
    }

    private var ink: Color {
        switch fill {
        case .strong: Tint.onStrong
        case .quiet: Tint.muted
        case .outline: Tint.ink
        case .light: inkOnLight
        case .danger: Tint.redInk
        }
    }
}

/// A button that is only its drawing: the label is what VoiceOver says.
struct IconButton: View {
    let art: Art
    let label: String
    var size = 48.0
    var drawn = 20.0
    var fill = Color.clear
    var ink = Tint.ink
    let action: () -> Void

    var body: some View {
        Button(action: action) {
            Icon(art: art, ink: ink, size: drawn)
                .frame(width: size, height: size)
                .background(fill, in: Circle())
                .contentShape(Circle())
        }
        .buttonStyle(.plain)
        .accessibilityLabel(label)
    }
}

struct Card<Content: View>: View {
    var edge = Tint.line
    var radius = 22.0
    var spacing = 12.0
    @ViewBuilder let content: Content

    var body: some View {
        VStack(alignment: .leading, spacing: spacing) { content }
            .padding(16)
            .frame(maxWidth: .infinity, alignment: .leading)
            .boxed(radius: radius, edge: edge, shade: 0.06)
    }
}

extension View {
    /// A panel with a thin edge.
    func boxed(radius: Double, fill: Color = Tint.panel, edge: Color = Tint.line, shade: Double = 0) -> some View {
        let shape = RoundedRectangle(cornerRadius: radius)
        // Of the panel alone: the shadow of the whole falls under its words too.
        let lifted = fill.shadow(.drop(color: .black.opacity(shade), radius: 1, y: 1))
        return background(lifted, in: shape).overlay(shape.strokeBorder(edge))
    }
}

/// A field of one or more lines in a pill, as the search and the box of the web.
struct PillField: View {
    let hint: String
    /// What it asks for, where the hint is only an example of the answer.
    var asks: String?
    @Binding var text: String
    var lines = 1
    var leading: Art?
    var ring = Tint.outline
    var keyboard = UIKeyboardType.default
    /// A password, which is not shown.
    var secret = false

    var body: some View {
        HStack(spacing: 10) {
            if let leading { Icon(art: leading, ink: Tint.muted, size: 16) }
            field
                .keyboardType(keyboard)
                .textInputAutocapitalization(asWritten ? .never : nil)
                .autocorrectionDisabled(asWritten)
                .letters(Letters.s16)
                .tint(Tint.blue)
                .accessibilityLabel(asks ?? hint)
        }
        .padding(.horizontal, 16)
        .padding(.vertical, 10)
        .frame(minHeight: 48)
        .boxed(radius: 24, edge: ring)
    }

    /// What is taken as typed, with no capital or correction of the system's.
    private var asWritten: Bool { secret || keyboard == .URL || keyboard == .emailAddress }

    @ViewBuilder
    private var field: some View {
        let prompt = Text(hint).foregroundStyle(Tint.muted)
        if secret {
            SecureField("", text: $text, prompt: prompt)
        } else {
            TextField("", text: $text, prompt: prompt, axis: lines > 1 ? .vertical : .horizontal)
                .lineLimit(1...lines)
        }
    }
}

/// The bar on top of a screen that was opened from another.
struct Header<Actions: View>: View {
    @Environment(\.words) var words
    @Environment(\.dismiss) var dismiss
    let title: String
    var under = ""
    /// Where going back means something other than leaving the screen.
    var back: (() -> Void)?
    /// What touching the title opens, where it names something with a page of its own.
    var opens: Screen?
    @ViewBuilder var actions: Actions

    var body: some View {
        HStack(spacing: 4) {
            IconButton(art: Icons.chevronLeft, label: words.back, size: 44, drawn: 22) {
                if let back { back() } else { dismiss() }
            }
            if let opens {
                NavigationLink(value: opens) { named }.buttonStyle(.plain).accessibilityIdentifier("headerOpens")
            } else {
                named
            }
            actions
        }
        .padding(.horizontal, 8)
        .padding(.vertical, 6)
    }

    private var named: some View {
        VStack(alignment: .leading, spacing: 0) {
            Text(title).letters(Letters.s16, .semibold).lineLimit(2).accessibilityAddTraits(.isHeader)
            if !under.isEmpty { Text(under).letters(Letters.s13).foregroundStyle(Tint.muted).lineLimit(1) }
        }
        .frame(maxWidth: .infinity, alignment: .leading)
        .contentShape(Rectangle())
    }
}

extension Header where Actions == EmptyView {
    init(title: String, back: (() -> Void)? = nil) {
        self.init(title: title, back: back) { EmptyView() }
    }
}

/// A word about something, as web/src/ui/Tag.svelte: in the colour of a field, or in one of its own.
struct Tag: View {
    let text: String
    var ink = Tint.ink
    var fill = Tint.field
    var art: Art?
    /// A small circle of this colour before the word, which says the state.
    var dot: Color?

    init(_ text: String, ink: Color = Tint.ink, fill: Color = Tint.field, art: Art? = nil, dot: Color? = nil) {
        self.text = text
        self.ink = ink
        self.fill = fill
        self.art = art
        self.dot = dot
    }

    var body: some View {
        HStack(spacing: 5) {
            if let dot { Circle().fill(dot).frame(width: 8, height: 8).accessibilityHidden(true) }
            if let art { Icon(art: art, ink: ink, size: 13) }
            Text(text).letters(Letters.s12, .medium).foregroundStyle(ink)
        }
        .padding(.horizontal, 10)
        .frame(minHeight: 26)
        .background(fill, in: Capsule())
    }
}

/// Orange, with how many wait for the person.
struct Count: View {
    let number: Int
    /// Dark over a menu of a background, as drawn.
    var ink = Color.white

    var body: some View {
        Text(String(number))
            .letters(Letters.s12, .semibold)
            .foregroundStyle(ink)
            .padding(.horizontal, 7)
            .frame(minWidth: 20, minHeight: 20)
            .background(Tint.orange, in: Capsule())
    }
}

/// A line that is on or off, the whole of it to touch.
struct SwitchLine: View {
    let label: String
    @Binding var on: Bool
    /// What stands under the name.
    var help = ""

    var body: some View {
        Toggle(isOn: $on) {
            VStack(alignment: .leading, spacing: 2) {
                Text(label).letters()
                if !help.isEmpty { Text(help).letters(Letters.s13).foregroundStyle(Tint.muted) }
            }
        }
        .tint(Tint.strong)
        .frame(minHeight: 48)
    }
}

/// A note under a field.
struct Note: View {
    let text: String
    let ink: Color
    let weight: Weight

    init(_ text: String, ink: Color = Tint.muted, weight: Weight = .regular) {
        self.text = text
        self.ink = ink
        self.weight = weight
    }

    var body: some View {
        Text(text).letters(Letters.s13, weight).foregroundStyle(ink)
    }
}

/// Why something was not done, said as soon as it shows.
struct Failure: View {
    let text: String

    var body: some View {
        if !text.isEmpty {
            Text(text)
                .letters()
                .foregroundStyle(Tint.redInk)
                .onAppear { AccessibilityNotification.Announcement(text).post() }
        }
    }
}

/// What the device refused the app, with the way to where it is allowed.
struct Refused: View {
    let text: String

    var body: some View {
        Failure(text: text)
        SettingsButton()
    }
}

/// Why a call did not begin, with the way to the settings when the microphone was refused.
struct CallFailure: View {
    let text: String
    @Environment(\.words) private var words

    var body: some View {
        if text == words.app_noMicrophone {
            Refused(text: text)
        } else {
            Failure(text: text)
        }
    }
}

/// Opens the page of the app in the settings of the device.
struct SettingsButton: View {
    var height = 48.0
    @Environment(\.words) private var words
    @Environment(\.openURL) private var openURL

    var body: some View {
        PillButton(text: words.app_openSettings, height: height) {
            if let page = URL(string: UIApplication.openSettingsURLString) { openURL(page) }
        }
    }
}

/// Items side by side that go on to the next line when they do not fit, as when the letters are large.
struct Flow: Layout {
    var spacing = 8.0

    func sizeThatFits(proposal: ProposedViewSize, subviews: Subviews, cache _: inout Void) -> CGSize {
        let found = places(subviews, within: proposal.width ?? .infinity)
        return CGSize(width: found.map(\.maxX).max() ?? 0, height: found.map(\.maxY).max() ?? 0)
    }

    func placeSubviews(in bounds: CGRect, proposal _: ProposedViewSize, subviews: Subviews, cache _: inout Void) {
        for (view, place) in zip(subviews, places(subviews, within: bounds.width)) {
            view.place(
                at: CGPoint(x: bounds.minX + place.minX, y: bounds.minY + place.minY),
                proposal: ProposedViewSize(place.size))
        }
    }

    private func places(_ subviews: Subviews, within width: Double) -> [CGRect] {
        var at = CGPoint.zero
        var row = 0.0
        return subviews.map { view in
            let size = view.sizeThatFits(ProposedViewSize(width: width, height: nil))
            if at.x > 0 && at.x + size.width > width {
                at = CGPoint(x: 0, y: at.y + row + spacing)
                row = 0
            }
            let place = CGRect(origin: at, size: size)
            at.x += size.width + spacing
            row = max(row, size.height)
            return place
        }
    }
}
