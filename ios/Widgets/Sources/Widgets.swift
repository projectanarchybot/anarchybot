// The widgets there are, each with the sizes its drawing has.
import AnarchyShared
import SwiftUI
import WidgetKit

private struct Framed: View {
    @Environment(\.widgetFamily) private var family
    let shown: Shown

    /// The one place a touch on the card itself leads to.
    private var place: URL? {
        switch shown.glimpse {
        case .note(let note): shown.url(note.tap)
        case .ask(let ask): shown.url(family == .systemSmall ? ask.talk : ask.open)
        case .one(let one): shown.url(one.open)
        case .said(let said): shown.url(said.open)
        case .next(let next): shown.url(next.open)
        case .day(let day): day.next.flatMap { shown.url($0.open) }
        case .tasks(let tasks): shown.url(tasks.open)
        case .habit(let habit): shown.url(habit.open)
        case .medicine(let medicine): shown.url(medicine.open)
        case .parcel(let parcel): shown.url(parcel.open)
        case .bill(let bill): shown.url(bill.open)
        case .dinner(let dinner): shown.url(dinner.open)
        case .shopping(let shopping): shown.url(shopping.open)
        case .board(let board): shown.url(board.open)
        case .progress(let progress): shown.url(progress.open)
        case .money(let money): shown.url(money.open)
        case .week(let week): shown.url(week.open)
        case .team: nil
        }
    }

    private var waits: Bool {
        if case .said(let said) = shown.glimpse { said.waits } else { false }
    }

    var body: some View {
        Group {
            switch family {
            case .accessoryCircular, .accessoryRectangular, .accessoryInline:
                LockView(shown: shown, family: family).containerBackground(for: .widget) { Color.clear }
            default:
                HomeView(shown: shown, family: family)
                    .widgetURL(place)
                    .containerBackground(for: .widget) {
                        ZStack {
                            Tint.card
                            if waits { ContainerRelativeShape().strokeBorder(Tint.orange, lineWidth: 2) }
                        }
                    }
            }
        }
        .foregroundStyle(Tint.ink)
        .environment(\.words, shown.words)
        .environment(\.locale, Locale(identifier: shown.language))
    }
}

@MainActor
private func made<Intent: Picks>(
    _ glance: Glance, _ picks: Intent.Type, _ families: [WidgetFamily]
) -> some WidgetConfiguration {
    // The words of the list of the system are in the files made from the web. Each name is put together before it is a
    // key: one written with a piece to fill in is another key, and WidgetKit ends the widgets over it.
    let name = glance == .team ? "bots" : glance.rawValue
    let (title, about) = ("app_widgetName_" + name, "app_widgetAbout_" + name)
    return AppIntentConfiguration(
        kind: "anarchy.\(glance.rawValue)", intent: picks, provider: Provider<Intent>(glance: glance)
    ) { Framed(shown: $0) }
    .configurationDisplayName(LocalizedStringKey(title))
    .description(LocalizedStringKey(about))
    .supportedFamilies(families)
}

struct AskWidget: Widget {
    var body: some WidgetConfiguration {
        made(.ask, BotIntent.self, [.systemMedium, .systemSmall, .accessoryCircular])
    }
}

struct BotWidget: Widget {
    var body: some WidgetConfiguration { made(.bot, BotIntent.self, [.systemSmall]) }
}

struct TeamWidget: Widget {
    var body: some WidgetConfiguration { made(.team, NothingIntent.self, [.systemMedium]) }
}

struct WaitingWidget: Widget {
    var body: some WidgetConfiguration {
        made(.waiting, RequestsIntent.self, [.systemMedium, .accessoryRectangular])
    }
}

struct DayWidget: Widget {
    var body: some WidgetConfiguration { made(.day, BotIntent.self, [.systemLarge, .systemSmall, .accessoryInline]) }
}

struct TasksWidget: Widget {
    var body: some WidgetConfiguration { made(.tasks, NothingIntent.self, [.systemMedium]) }
}

struct HabitWidget: Widget {
    var body: some WidgetConfiguration { made(.habit, NothingIntent.self, [.systemSmall, .accessoryCircular]) }
}

struct MedicineWidget: Widget {
    var body: some WidgetConfiguration { made(.medicine, NothingIntent.self, [.systemSmall]) }
}

struct ParcelWidget: Widget {
    var body: some WidgetConfiguration { made(.parcel, NothingIntent.self, [.systemSmall]) }
}

struct BillWidget: Widget {
    var body: some WidgetConfiguration { made(.bill, MoneyIntent.self, [.systemMedium]) }
}

struct MenuWidget: Widget {
    var body: some WidgetConfiguration { made(.menu, NothingIntent.self, [.systemMedium]) }
}

struct ShoppingWidget: Widget {
    var body: some WidgetConfiguration { made(.shopping, NothingIntent.self, [.systemLarge]) }
}

struct BoardWidget: Widget {
    var body: some WidgetConfiguration { made(.board, RequestsIntent.self, [.systemLarge]) }
}

struct ProgressWidget: Widget {
    var body: some WidgetConfiguration { made(.progress, RequestsIntent.self, [.systemMedium]) }
}

struct MoneyWidget: Widget {
    var body: some WidgetConfiguration { made(.money, MoneyIntent.self, [.systemSmall]) }
}

struct WeekWidget: Widget {
    var body: some WidgetConfiguration { made(.week, MoneyIntent.self, [.systemLarge]) }
}

struct MorningWidget: Widget {
    var body: some WidgetConfiguration { made(.morning, NothingIntent.self, [.systemMedium]) }
}

/// A builder takes ten at most.
private struct Second: WidgetBundle {
    var body: some Widget {
        BillWidget()
        MenuWidget()
        ShoppingWidget()
        BoardWidget()
        ProgressWidget()
        MoneyWidget()
        WeekWidget()
        MorningWidget()
        WorkWidget()
    }
}

@main
struct AnarchyWidgets: WidgetBundle {
    var body: some Widget {
        AskWidget()
        BotWidget()
        TeamWidget()
        WaitingWidget()
        DayWidget()
        TasksWidget()
        HabitWidget()
        MedicineWidget()
        ParcelWidget()
        Second().body
    }
}
