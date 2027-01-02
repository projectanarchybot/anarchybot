// "É você entrando?": somebody came with the account and waits for who is already in
// (web/src/anywhere/ArrivalDialog.svelte).
import AnarchyShared
import SwiftUI

struct ArrivalAsk: ViewModifier {
    let graph: Graph

    @Environment(\.scenePhase) var phase
    /// Closed without an answer: who came still waits, and coming back to the app asks again.
    @State var left: Set<String> = []

    private var waiting: Arrival? {
        guard graph.team.owns else { return nil }
        return graph.team.workspace?.anywhere?.arrivals.first { !left.contains($0.id) }
    }

    func body(content: Content) -> some View {
        let shown = waiting
        content
            .sheet(item: Binding(get: { shown }, set: { if $0 == nil, let shown { left.insert(shown.id) } })) {
                arrival in
                ArrivalSheet(arrival: arrival) { yes in
                    guard let session = graph.session else { return "offline" }
                    return await session.refusal(.answerArrival(arrival.id, yes: yes))
                }
            }
            .onChange(of: phase) { if phase == .background { left = [] } }
    }
}

/// The ask by itself, which the test of the screen draws with no server behind it.
struct ArrivalSheet: View {
    @Environment(\.words) var words
    @Environment(\.pages) var pages
    let arrival: Arrival
    /// Takes the answer to the server: why it refused it, if it did.
    let answer: (Bool) async -> String?
    @State var failure = ""
    @State var sent = false

    var body: some View {
        SheetBox(title: pages.arrival_title) {
            Card(edge: Tint.field) {
                HStack(spacing: 12) {
                    Icon(art: Icons.smartphone, ink: Tint.violet, size: 36, lit: true)
                    VStack(alignment: .leading, spacing: 0) {
                        Text(pages.deviceKind(arrival)).letters(Letters.s15, .semibold)
                        Note(arrival.near.map { pages.arrival_near($0) } ?? pages.arrival_now)
                    }
                    .frame(maxWidth: .infinity, alignment: .leading)
                }
                .accessibilityElement(children: .combine)
            }
            Text(pages.arrival_text).letters().foregroundStyle(Tint.muted)
            Failure(text: failure)
        } foot: {
            HStack(spacing: 8) {
                PillButton(text: pages.arrival_notMine, fill: .quiet, wide: true) { say(false) }
                PillButton(text: pages.arrival_mine, fill: .strong, wide: true) { say(true) }
                    .accessibilityIdentifier("arrivalYes")
            }
            .disabled(sent)
        }
    }

    /// The one who waits leaves the workspace once the answer is taken, and the sheet with it.
    private func say(_ yes: Bool) {
        sent = true
        failure = ""
        Task {
            let reason = await answer(yes)
            failure = words.refused(reason)
            sent = reason == nil
        }
    }
}
