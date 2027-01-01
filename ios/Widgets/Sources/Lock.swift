// The lock screen, of one colour and small: what may be seen by whoever picks the phone up.
import AnarchyShared
import SwiftUI
import WidgetKit

struct LockView: View {
    @Environment(\.widgetFamily) private var family
    let shown: Shown

    var body: some View {
        switch (family, shown.glimpse) {
        case (.accessoryCircular, .ask(let ask)):
            ZStack {
                AccessoryWidgetBackground()
                Icon(art: Icons.mic, ink: .primary, size: 26)
            }
            .widgetURL(shown.url(ask.talk))
            .accessibilityLabel(shown.words.talk)
        case (.accessoryCircular, .habit(let habit)):
            Gauge(value: Double(min(habit.done, habit.of)), in: 0...Double(max(habit.of, 1))) {
                Text(habit.label)
            } currentValueLabel: {
                Text(habit.count).privacySensitive()
            }
            .gaugeStyle(.accessoryCircularCapacity)
        case (.accessoryRectangular, .said(let said)):
            VStack(alignment: .leading) {
                ForEach(said.locked.indices, id: \.self) { at in
                    Text(said.locked[at]).font(at == 0 ? .headline : .body).lineLimit(1)
                }
            }
            .frame(maxWidth: .infinity, alignment: .leading)
            .widgetURL(shown.url(said.open))
        case (.accessoryInline, .day(let day)):
            Text(day.next?.line ?? day.nothing.title).privacySensitive()
        case (_, .note(let note)):
            Text(family == .accessoryCircular ? "anarchy" : note.title)
        default:
            Text("anarchy")
        }
    }
}
