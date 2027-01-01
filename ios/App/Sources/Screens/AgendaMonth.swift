// The month of the agenda, as web/src/agenda/Month.svelte on a phone: whole weeks, a dot for each thing of a
// day, and under them what the chosen day has.
import AnarchyShared
import SwiftUI

private let mostDots = 3

/// The name of the month between the ways to the one before and the one after.
struct MonthHead: View {
    @Environment(\.words) private var words
    /// Its first day.
    let month: String
    let turn: (Int) -> Void

    var body: some View {
        HStack(spacing: 8) {
            IconButton(art: Icons.chevronLeft, label: words.agendaPage_previousMonth, size: 44) { turn(-1) }
            Text(Days.date(month).map { words.monthTitle($0) } ?? "")
                .letters(Letters.s15, .semibold)
                .frame(maxWidth: .infinity)
            IconButton(art: Icons.chevronRight, label: words.agendaPage_nextMonth, size: 44) { turn(1) }
        }
    }
}

struct MonthGrid: View {
    @Environment(\.words) private var words
    let days: [String]
    let month: String
    let listed: String
    let entries: [Booked]
    let choose: (String) -> Void

    private let columns = Array(repeating: GridItem(.flexible(), spacing: 0), count: 7)

    var body: some View {
        let today = Days.text(Date())
        LazyVGrid(columns: columns, spacing: 2) {
            ForEach(days.prefix(7), id: \.self) { day in
                Text(Days.date(day).map { words.dayLetter($0) } ?? "")
                    .letters(Letters.s12)
                    .foregroundStyle(Tint.muted)
                    .accessibilityHidden(true)
            }
            ForEach(days, id: \.self) { day in cell(day, today: today) }
        }
        // Seven side by side have no room for letters larger than this.
        .dynamicTypeSize(...DynamicTypeSize.accessibility1)
        .accessibilityElement(children: .contain)
        .accessibilityLabel(words.agendaPage_days)
    }

    private func cell(_ day: String, today: String) -> some View {
        let held = entries.filter { $0.day <= day && $0.until >= day }
        let on = day == listed
        let number = Days.date(day).map { Days.calendar().component(.day, from: $0) } ?? 0
        let heard = words.dayHeading(day)
        return Button {
            choose(day)
        } label: {
            VStack(spacing: 2) {
                Text(String(number))
                    .letters(Letters.s15, .semibold)
                    .foregroundStyle(
                        day == today ? Tint.onStrong : day.prefix(7) == month.prefix(7) ? Tint.ink : Tint.muted
                    )
                    .frame(minWidth: 30, minHeight: 30)
                    .background(day == today ? Tint.strong : on ? Tint.field : .clear, in: Circle())
                HStack(spacing: 2) {
                    ForEach(held.prefix(mostDots)) { Circle().fill(tone($0.tone)).frame(width: 6, height: 6) }
                }
                .frame(height: 6)
            }
            .frame(maxWidth: .infinity, minHeight: 48)
            .contentShape(Rectangle())
        }
        .buttonStyle(.plain)
        .accessibilityLabel(held.isEmpty ? heard : "\(heard), \(words.agendaPage_marked(held.count))")
        .accessibilityAddTraits(on ? .isSelected : [])
        .accessibilityIdentifier("day-\(day)")
    }
}
