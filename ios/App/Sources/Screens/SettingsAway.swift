// "Ausência", under who one is: until when, who answers the requests meanwhile and whether routines go on
// (web/src/settings/OutCard.svelte and OutDialog.svelte).
import AnarchyShared
import SwiftUI

extension Graph {
    /// Another person by their name; who asks, as "you".
    func person(_ id: String, _ words: any Words) -> String {
        team.workspace?.people.first { $0.id == id && $0.id != team.workspace?.me?.id }?.name ?? words.you
    }
}

struct AwayCard: View {
    @Environment(\.words) private var words
    @Environment(\.pages) private var pages
    let graph: Graph
    @State var choosing = false

    var body: some View {
        FromServer(graph: graph, answers: StandIns.self, command: .away(), field: "standIns") { away, change in
            let now = Int64(Date().timeIntervalSince1970 * 1000)
            let mine = away.mine.flatMap { $0.until > now ? $0 : nil }
            Card {
                DetailRow(title: pages.outOfOffice_title, detail: line(mine)) {
                    if mine == nil {
                        PillButton(text: pages.outOfOffice_set, height: 44) { choosing = true }
                            .accessibilityIdentifier("setAway")
                    } else {
                        PillButton(text: pages.outOfOffice_back, height: 44) { change([.comeBack()]) }
                            .accessibilityIdentifier("comeBack")
                    }
                }
            }
            .sheet(isPresented: $choosing) {
                AwaySheet(graph: graph, helpers: away.helpers) { change([$0]) }
            }
        }
    }

    private func line(_ mine: StandIn?) -> String {
        guard let mine else { return pages.outOfOffice_lineShort }
        let answers = mine.delegate.map { delegate in
            mine.accepted
                ? pages.outOfOffice_answers(graph.person(delegate, words))
                : pages.outOfOffice_waitingYes(graph.person(delegate, words))
        }
        let day = words.shortDay(Date(timeIntervalSince1970: Double(mine.until) / 1000))
        // No full stop between the two: the date may end in one.
        return "\(pages.outOfOffice_away(day)) · \(answers ?? pages.outOfOffice_nobodyAnswers)"
    }
}

private struct AwaySheet: View {
    @Environment(\.words) private var words
    @Environment(\.pages) private var pages
    @Environment(\.dismiss) private var dismiss
    let graph: Graph
    let helpers: [String]
    let send: (Command) -> Void
    @State private var back = Days.text(tomorrow())
    @State private var delegate = ""
    @State private var routines = true

    private static func tomorrow() -> Date {
        Calendar.current.date(byAdding: .day, value: 1, to: Date()) ?? Date()
    }

    var body: some View {
        let past = back < Days.text(Self.tomorrow())
        SheetBox(title: pages.outOfOffice_title) {
            DayField(label: pages.outOfOffice_until, value: $back)
            if past { Failure(text: pages.outOfOffice_pastDay) }
            if !helpers.isEmpty {
                Pick(
                    name: pages.outOfOffice_delegate,
                    options: [(value: "", text: pages.outOfOffice_noDelegate)]
                        + helpers.map { (value: $0, text: graph.person($0, words)) },
                    chosen: delegate
                ) { delegate = $0 }
                Note(pages.outOfOffice_delegateHelp)
            }
            SwitchLine(label: pages.outOfOffice_routines, on: $routines, help: pages.outOfOffice_routinesHelp)
            Submit(text: pages.outOfOffice_start) {
                // The day of the return begins here, where the person is.
                guard let until = Days.moment(back, "00:00") else { return }
                send(.goAway(until: until, delegate: delegate.isEmpty ? nil : delegate, routines: routines))
                dismiss()
            }
            .disabled(past)
            .accessibilityIdentifier("startAway")
            PillButton(text: words.cancel, fill: .quiet, wide: true) { dismiss() }
        }
    }
}
