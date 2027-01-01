// What the widgets are drawn with: the pieces of the approved drawing `widgets`, with the faces, icons,
// colours and letters of the app.
import AnarchyShared
import AppIntents
import SwiftUI
import WidgetKit

/// What one drawing of a widget is made of.
struct Shown: TimelineEntry {
    let date: Date
    let glimpse: Glimpse
    let words: any Words
    let language: String
    /// Whom a button acts as.
    var server = ""
    var person = ""
}

/// A place of the app, as the widget asks it to open.
func address(_ place: String) -> URL? {
    var parts = URLComponents()
    parts.scheme = "anarchy"
    parts.host = "go"
    parts.queryItems = [URLQueryItem(name: "to", value: place)]
    return parts.url
}

extension Shown {
    func url(_ tap: Tap) -> URL? {
        if case .open(let place) = tap { address(place) } else { nil }
    }
}

/// Something touched on a widget: it opens a place, or does its deed without opening the app.
struct Touched<Label: View>: View {
    let shown: Shown
    let tap: Tap
    @ViewBuilder let label: () -> Label

    var body: some View {
        switch tap {
        case .open(let place):
            if let url = address(place) { Link(destination: url, label: label) } else { label() }
        case .act(let act):
            Button(intent: PressIntent(server: shown.server, person: shown.person, act: act), label: label)
                .buttonStyle(.plain)
        case .call(let bot):
            Button(intent: CallBotIntent(bot: bot), label: label).buttonStyle(.plain)
        case .hear, .choose:
            label()
        }
    }
}

struct Line: View {
    let text: String
    var size = Letters.s13
    var weight = Weight.regular
    var ink = Tint.ink
    var lines = 1

    var body: some View {
        Text(text).letters(size, weight).foregroundStyle(ink).lineLimit(lines).minimumScaleFactor(0.8)
    }
}

func ink(_ tone: String) -> Color {
    switch tone {
    case "greenInk": Tint.greenInk
    case "orangeInk": Tint.orangeInk
    case "muted": Tint.muted
    default: Tint.ink
    }
}

struct Portrait: View {
    let face: Face
    var size = 52.0

    var body: some View {
        BotFace(shape: face.shape, tone: tone(face.color), size: size, state: face.state)
            .widgetAccentable()
    }
}

/// The pills under a card: the strong one dark.
struct Presses: View {
    let shown: Shown
    let keys: [Glimpse.Press]

    var body: some View {
        HStack(spacing: 8) {
            ForEach(keys.indices, id: \.self) { at in
                let key = keys[at]
                Touched(shown: shown, tap: key.tap) {
                    KeyLabel(label: key.label, strong: key.strong, art: key.art)
                }
            }
        }
    }
}

struct KeyLabel: View {
    let label: String
    var strong = false
    var art: Art?

    var body: some View {
        HStack(spacing: 6) {
            if let art { Icon(art: art, ink: strong ? Tint.onStrong : Tint.ink, size: 16) }
            Line(text: label, weight: .semibold, ink: strong ? Tint.onStrong : Tint.ink)
        }
        .frame(maxWidth: .infinity, minHeight: 44)
        .background(strong ? Tint.strong : Tint.field, in: Capsule())
    }
}

/// A round button, as the microphone and the plus.
struct Disc: View {
    let shown: Shown
    let art: Art
    let label: String
    let tap: Tap
    var fill = Tint.violet
    var size = 44.0

    var body: some View {
        Touched(shown: shown, tap: tap) {
            Icon(art: art, ink: .white, size: size / 2)
                .frame(width: size, height: size)
                .background(fill, in: Circle())
        }
        .accessibilityLabel(label)
    }
}

struct Bar: View {
    let part: Double
    let color: Color

    var body: some View {
        GeometryReader { room in
            ZStack(alignment: .leading) {
                Capsule().fill(Tint.field)
                if part > 0 {
                    Capsule().fill(color).frame(width: max(8, room.size.width * part)).widgetAccentable()
                }
            }
        }
        .frame(height: 8)
        .accessibilityHidden(true)
    }
}

/// A task or a line of the list: the circle that marks it, its words and what comes at the end.
struct MarkRow: View {
    let shown: Shown
    let mark: Glimpse.Mark

    var body: some View {
        let row = HStack(spacing: 10) {
            ZStack {
                if mark.done {
                    Circle().fill(Tint.green)
                    Icon(art: Icons.check, ink: .white, size: 14)
                } else {
                    Circle().strokeBorder(Tint.muted, lineWidth: 2)
                }
            }
            .frame(width: 24, height: 24)
            Line(text: mark.title, size: Letters.s15, ink: mark.done ? Tint.muted : Tint.ink)
            Spacer(minLength: 8)
            Line(text: mark.end, ink: Tint.muted)
        }
        .frame(minHeight: 40)
        .accessibilityAddTraits(mark.done ? .isSelected : [])
        if let tap = mark.tap {
            Touched(shown: shown, tap: tap) { row }
        } else {
            row
        }
    }
}

/// The drawing or face, a title and a line under it: the top of most cards.
struct Head<Picture: View>: View {
    let title: String
    var line = ""
    var lineInk = Tint.muted
    var end = ""
    @ViewBuilder let picture: () -> Picture

    var body: some View {
        HStack(spacing: 12) {
            picture()
            VStack(alignment: .leading, spacing: 0) {
                Line(text: title, size: Letters.s15, weight: .semibold, lines: 2)
                if !line.isEmpty { Line(text: line, ink: lineInk, lines: 2) }
            }
            Spacer(minLength: 4)
            if !end.isEmpty { Line(text: end, ink: Tint.muted) }
        }
    }
}
