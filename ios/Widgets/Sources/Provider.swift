// One provider for every widget: what it shows comes out of what is on the device, refreshed when the
// server answers, and only the size changes how it is drawn.
import AnarchyShared
import SwiftUI
import WidgetKit

/// How often the system is asked to look again.
private let again: TimeInterval = 60 * 60

@MainActor
private func draw(_ glance: Glance, _ picks: some Picks, at date: Date) -> Shown {
    let snapshot = shelf?.snapshot
    let language = snapshot?.language ?? Locale.preferredLanguages.first.map { String($0.prefix(2)) } ?? "en"
    let said = words(for: language)
    let input = Input(
        words: said, team: snapshot?.team, choice: snapshot.flatMap { choice(picks, glance, $0) },
        server: snapshot?.server ?? "", fetched: shelf?.fetched ?? Fetched(), pending: shelf?.pending ?? [],
        now: Int64(date.timeIntervalSince1970 * 1000))
    return Shown(
        date: date, glimpse: glimpse(of: glance, input), words: said, language: language,
        server: snapshot?.server ?? "", person: snapshot?.team.me ?? "")
}

struct Provider<Intent: Picks>: AppIntentTimelineProvider {
    let glance: Glance

    func placeholder(in _: Context) -> Shown {
        Shown(date: Date(), glimpse: .note(.empty), words: words(for: "en"), language: "en")
    }

    func snapshot(for configuration: Intent, in context: Context) async -> Shown {
        let shown = await draw(glance, configuration, at: Date())
        // The list of the system shows what a widget is for, and nothing of anybody.
        guard context.isPreview else { return shown }
        return Shown(
            date: shown.date, glimpse: preview(of: glance, shown.words), words: shown.words, language: shown.language)
    }

    func timeline(for configuration: Intent, in _: Context) async -> Timeline<Shown> {
        if !glance.reads.isEmpty || glance.readsAgenda || glance.asksMoney || glance == .morning {
            await lookAfresh([glance])
        }
        let now = Date()
        // What is of today stops being said so when the day turns.
        let midnight = Calendar.current.startOfDay(for: now.addingTimeInterval(24 * 60 * 60))
        let entries = await [draw(glance, configuration, at: now), draw(glance, configuration, at: midnight)]
        return Timeline(entries: entries, policy: .after(now.addingTimeInterval(again)))
    }
}
