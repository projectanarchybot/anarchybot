// What the server says of itself wherever the person is, as the Android ServerNews.kt: the removal that is
// coming, the restart, why it was out, and that the bots are paused.
import AnarchyShared
import SwiftUI

/// How long the server is out when it starts again.
private let outFor: Int64 = 60_000
/// One that starts right away is not warned about.
private let rightAway: Int64 = 2_000
private let minute: Int64 = 60_000

private func milliseconds(_ date: Date) -> Int64 {
    Int64(date.timeIntervalSince1970 * 1000)
}

struct ServerNews: ViewModifier {
    let graph: Graph

    func body(content: Content) -> some View {
        VStack(spacing: 0) {
            content
            RestartNews(graph: graph)
        }
        // Only giving up leaves it: closing it would lose the way to do so.
        .sheet(isPresented: Binding(get: { removing }, set: { _ in })) {
            RemovalSheet(graph: graph)
                .interactiveDismissDisabled()
        }
    }

    private var removing: Bool { graph.team.workspace?.removal != nil && !graph.locked }
}

private struct RemovalSheet: View {
    @Environment(\.words) var words
    @Environment(\.pages) var pages
    let graph: Graph
    @State private var failed = ""
    @State private var taken: URL?
    @State private var taking = false

    var body: some View {
        if let removal = graph.team.workspace?.removal {
            SheetBox(title: pages.care_removing_going(graph.team.workspace?.serverName ?? "anarchy")) {
                Failure(text: failed)
                TimelineView(.periodic(from: .now, by: 1)) { time in
                    Text(said(removal, at: time.date)).letters()
                }
                .accessibilityAddTraits(.updatesFrequently)
                Text(removal.programGoes ? pages.care_removing_programGoes : pages.care_removing_programStays)
                    .letters(Letters.s13).foregroundStyle(Tint.muted)
                if !removal.erasing {
                    if removal.download {
                        Submit(text: pages.care_removing_takeIt, action: take)
                            .disabled(taking)
                            .accessibilityIdentifier("takeCopy")
                    }
                    PillButton(
                        text: pages.care_removing_giveUp, fill: removal.download ? .outline : .strong, height: 52,
                        wide: true
                    ) {
                        Task { failed = await graph.refused(.giveUpRemoval()) }
                    }
                    .accessibilityIdentifier("giveUpRemoval")
                }
            }
            .fileMover(
                isPresented: Binding(get: { taken != nil }, set: { if !$0 { taken = nil } }), file: taken
            ) { result in
                if case .failure = result { failed = words.refusal["notCopied"] ?? "" }
            }
        }
    }

    private func said(_ removal: Removing, at now: Date) -> String {
        if removal.erasing { return pages.care_removing_erasing }
        if let at = removal.at { return pages.care_removing_erasesIn(stopwatch(max(0, at - milliseconds(now)))) }
        return removal.download ? pages.care_removing_take : pages.care_removing_copying
    }

    /// Brings the backup made before removing, and the person chooses where it stays.
    private func take() {
        failed = ""
        taking = true
        Task {
            let (found, reason): (CopyAddress?, String) = await graph.answered(.downloadCopy(), "care")
            if let found {
                taken = await graph.fetched(found.address, as: "anarchy.tar.gz")
                if taken == nil { failed = words.refusal["notCopied"] ?? "" }
            } else {
                failed = reason
            }
            taking = false
        }
    }
}

/// The restart that is coming, or why the server was out until a moment ago.
private struct RestartNews: View {
    @Environment(\.words) var words
    @Environment(\.pages) var pages
    let graph: Graph
    @State private var failed = ""

    var body: some View {
        if let coming = graph.team.workspace?.restarting {
            // While it is out, the line of the screen says it.
            if graph.team.link == .online { warning(coming) }
        } else if let out = graph.team.workspace?.wasOut, out.at != graph.choices.outRead {
            notice(
                Icons.server, Tint.orange, pages.care_happened_out[out.why ?? ""] ?? pages.care_restart_wasUpdated,
                pages.care_restart_outFor(workTime(out.at - out.from, locale: words.locale))
            ) {
                PillButton(text: pages.care_restart_gotIt, fill: .light, height: 44) { graph.choices.outRead = out.at }
                    .accessibilityIdentifier("gotIt")
            }
        }
    }

    private func warning(_ coming: Restarting) -> some View {
        TimelineView(.periodic(from: .now, by: 1)) { time in
            let left = coming.at - milliseconds(time.date)
            if left > rightAway {
                let minutes = Int((left + minute - 1) / minute)
                let back = clock(coming.at + outFor, locale: words.locale)
                VStack(alignment: .leading, spacing: 8) {
                    Failure(text: failed)
                    notice(
                        Icons.refresh, Tint.blue, pages.care_restart_back(back),
                        coming.update ? pages.care_restart_updateIn(minutes) : pages.care_restart_restartIn(minutes)
                    ) {
                        PillButton(text: pages.care_restart_notNow, fill: .light, height: 44) {
                            Task { failed = await graph.refused(.postponeRestart()) }
                        }
                        .accessibilityIdentifier("notNow")
                    }
                }
            }
        }
    }

    /// The black pill, with something of the server in it and one button.
    private func notice<End: View>(
        _ art: Art, _ ink: Color, _ title: String, _ detail: String, @ViewBuilder end: () -> End
    ) -> some View {
        HStack(spacing: 12) {
            Icon(art: art, ink: ink, size: 32)
            VStack(alignment: .leading, spacing: 0) {
                Text(title).letters(Letters.s15, .semibold).foregroundStyle(.white)
                Text(detail).letters(Letters.s13).foregroundStyle(Tint.pillMuted)
            }
            .frame(maxWidth: .infinity, alignment: .leading)
            .accessibilityElement(children: .combine)
            end()
        }
        .padding(.horizontal, 12)
        .padding(.vertical, 8)
        .background(Tint.pill, in: RoundedRectangle(cornerRadius: 30))
        .padding(.horizontal, 12)
        .padding(.vertical, 8)
        .accessibilityElement(children: .contain)
        .onAppear { AccessibilityNotification.Announcement("\(title). \(detail)").post() }
    }
}

/// Said where one writes while every bot is paused: what is sent waits.
struct PausedNotice: View {
    @Environment(\.pages) var pages
    let graph: Graph
    @State private var failed = ""

    var body: some View {
        Failure(text: failed)
        DetailRow(title: pages.care_paused_title, detail: pages.care_paused_detail) {
            Icon(art: Icons.pause, ink: Tint.orange, size: 24)
        } end: {
            if graph.team.owns {
                PillButton(text: pages.care_paused_resume, height: 44) {
                    Task { failed = await graph.refused(.setBotsPaused(false)) }
                }
                .accessibilityIdentifier("resumeBots")
            }
        }
    }
}
