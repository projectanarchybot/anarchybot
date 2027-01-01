// What the first screen says of the day: the question to who has been away, the flows going on and what
// is due today, as the Home of Android.
import AnarchyShared
import SwiftUI

/// Asks whether the routines go on, with the face of the main bot, which waits for the answer.
struct AwayCard: View {
    @Environment(\.words) var words
    let graph: Graph
    let main: Agent
    let away: Away
    /// The first of what waits has the edge of it.
    let first: Bool

    var body: some View {
        Card(edge: first ? Tint.orange : Tint.line) {
            HStack(spacing: 12) {
                BotFace(shape: main.shape, tone: tone(main.color), size: 44, state: .waiting)
                VStack(alignment: .leading, spacing: 0) {
                    Title(words.homePage_away_title, size: Letters.s16)
                    Note(words.homePage_away_since(away.days), ink: Tint.orangeInk)
                }
            }
            Text(words.homePage_away_text(away.routines, away.daysLeft(at: now()))).letters()
            HStack(spacing: 8) {
                PillButton(text: words.homePage_away_pause, wide: true) { answer(false) }
                    .accessibilityIdentifier("pauseRoutines")
                PillButton(text: words.homePage_away_keep, fill: .strong, wide: true) { answer(true) }
                    .accessibilityIdentifier("keepRoutines")
            }
        }
    }

    private func answer(_ keep: Bool) {
        graph.tell { $0.write(.keepRoutines(keep)) }
    }
}

/// A flow going on: its name and the way to its conversation.
struct RunCard: View {
    @Environment(\.words) var words
    let way: Way
    let run: FlowRun

    var body: some View {
        Card {
            HStack(spacing: 8) {
                Title(run.name, size: Letters.s16).frame(maxWidth: .infinity, alignment: .leading)
                IconButton(art: Icons.chevronRight, label: words.homePage_open, size: 44) {
                    way.go(.chat(run.conversationId, []))
                }
            }
        }
    }
}

/// Appointments, reminders, bills and the rest of today.
struct DueToday: View {
    @Environment(\.words) var words
    let due: [Item]

    var body: some View {
        VStack(alignment: .leading, spacing: 4) {
            Title(words.homePage_today, size: Letters.s16)
            ForEach(due) { DueRow(item: $0) }
        }
    }
}

/// How each kind of thing is drawn in the list of the day.
private func drawn(_ kind: String) -> (art: Art, ink: Color) {
    switch kind {
    case "appointment": (Icons.mapPin, Tint.blue)
    case "bill", "subscription": (Icons.receipt, Tint.green)
    case "contact": (Icons.gift, Tint.violet)
    case "reminder": (Icons.bell, Tint.violet)
    default: (Icons.calendarClock, Tint.muted)
    }
}

private struct DueRow: View {
    @Environment(\.words) var words
    let item: Item
    @State private var copied = false

    var body: some View {
        let look = drawn(item.kind)
        let note = item.dueNote(words)
        HStack(spacing: 12) {
            HStack(spacing: 12) {
                Text(item.dueAt.map { Days.time(at: $0) } ?? "")
                    .letters()
                    .lineLimit(1)
                    .fixedSize()
                    .frame(minWidth: 48, alignment: .leading)
                Icon(art: look.art, ink: look.ink, size: 36)
                VStack(alignment: .leading, spacing: 0) {
                    Text(item.kind == "bill" ? words.homePage_due(item.title) : item.title)
                        .letters(Letters.s15, .semibold)
                        .lineLimit(2)
                    if !note.isEmpty { Note(note).lineLimit(1) }
                }
                .frame(maxWidth: .infinity, alignment: .leading)
            }
            .accessibilityElement(children: .combine)
            if let label = item.payLabel(words) {
                PillButton(text: copied ? words.copied : label, height: 44) {
                    UIPasteboard.general.string = item.field("pay_code")
                    copied = true
                    AccessibilityNotification.Announcement(words.copied).post()
                }
            }
        }
        .frame(minHeight: 56)
    }
}
