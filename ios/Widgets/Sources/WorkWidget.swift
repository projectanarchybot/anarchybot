// The work that goes on, on the lock screen and in the island, as the drawing `widgetsios` has it. The lock
// screen says who works and how far, never of what; the island is only seen unlocked.
import ActivityKit
import AnarchyShared
import AppIntents
import SwiftUI
import WidgetKit

/// The system ends what runs for longer.
private let longest: TimeInterval = 8 * 60 * 60

/// What is drawn of one work, in its language.
private struct OfWork {
    let going: Going
    let work: Work
    let stale: Bool
    let words: any Words

    init(_ context: ActivityViewContext<Work>) {
        going = context.state
        work = context.attributes
        stale = context.isStale
        words = AnarchyShared.words(for: context.attributes.language)
    }

    var face: Face {
        Face(shape: going.shape, color: going.color, state: going.asks == nil ? .working : .waiting)
    }

    var open: URL? { address("#/conversa/\(going.conversation)") }

    /// What the lock screen says.
    var locked: (title: String, line: String) {
        if going.asks != nil { return (words.app_waitsForYou(going.name), words.app_unlockToRead) }
        let state = words.botState[BotState.working.rawValue] ?? ""
        return (going.name, going.steps == 0 ? state : words.app_stepOf(going.step + 1, going.steps))
    }
}

/// How long it has been going; without news, since when that is what is known.
private struct Elapsed: View {
    let drawn: OfWork

    var body: some View {
        if let since = drawn.going.since {
            let from = Date(timeIntervalSince1970: Double(since) / 1000)
            if drawn.stale {
                Line(text: drawn.words.app_oldSince(from.formatted(date: .omitted, time: .shortened)), ink: Tint.muted)
            } else {
                Text(timerInterval: from...from.addingTimeInterval(longest), countsDown: false)
                    .monospacedDigit()
                    .multilineTextAlignment(.trailing)
                    .foregroundStyle(Tint.green)
                    .frame(maxWidth: 64)
            }
        }
    }
}

private struct Keys: View {
    let drawn: OfWork

    var body: some View {
        HStack(spacing: 8) {
            if let asks = drawn.going.asks {
                if let open = drawn.open {
                    Link(destination: open) { KeyLabel(label: drawn.words.app_readIt) }
                }
                if asks.answerable {
                    let act = Act(deed: .yes, target: asks.approval)
                    Button(intent: PressIntent(server: drawn.work.server, person: drawn.work.person, act: act)) {
                        KeyLabel(label: asks.sends ? drawn.words.send : drawn.words.authorize, strong: true)
                    }
                    .buttonStyle(.plain)
                }
            } else {
                let stop = StopIntent(
                    server: drawn.work.server, person: drawn.work.person, conversation: drawn.going.conversation,
                    agent: drawn.going.agent)
                Button(intent: stop) { KeyLabel(label: drawn.words.app_stopIt) }.buttonStyle(.plain)
                if let open = drawn.open {
                    Link(destination: open) { KeyLabel(label: drawn.words.app_openIt, strong: true) }
                }
            }
        }
    }
}

private struct Steps: View {
    let going: Going

    var body: some View {
        if going.asks == nil, going.steps > 0 {
            Bar(part: Double(going.step) / Double(going.steps), color: Tint.green)
        }
    }
}

private struct Told: View {
    let drawn: OfWork
    let title: String
    let line: String

    var body: some View {
        Head(title: title, line: line, lineInk: drawn.going.asks == nil ? Tint.muted : Tint.orangeInk) {
            Portrait(face: drawn.face, size: 44)
        }
    }
}

struct WorkWidget: Widget {
    var body: some WidgetConfiguration {
        ActivityConfiguration(for: Work.self) { context in
            let drawn = OfWork(context)
            let locked = drawn.locked
            VStack(spacing: 10) {
                HStack(spacing: 8) {
                    Told(drawn: drawn, title: locked.title, line: locked.line)
                    Elapsed(drawn: drawn)
                }
                Steps(going: drawn.going)
                Keys(drawn: drawn)
            }
            .padding(16)
            .foregroundStyle(Tint.ink)
            .environment(\.colorScheme, .dark)
            .activityBackgroundTint(Color.black.opacity(0.8))
            .widgetURL(drawn.open)
        } dynamicIsland: { context in
            let drawn = OfWork(context)
            let asks = drawn.going.asks
            return DynamicIsland {
                DynamicIslandExpandedRegion(.bottom) {
                    VStack(spacing: 10) {
                        HStack(spacing: 8) {
                            Told(
                                drawn: drawn, title: asks?.title ?? drawn.going.title,
                                line: asks?.about ?? drawn.going.line)
                            if asks == nil { Elapsed(drawn: drawn) }
                        }
                        Steps(going: drawn.going)
                        Keys(drawn: drawn)
                    }
                    .foregroundStyle(Tint.ink)
                    .environment(\.colorScheme, .dark)
                }
            } compactLeading: {
                Portrait(face: drawn.face, size: 24)
            } compactTrailing: {
                Elapsed(drawn: drawn)
            } minimal: {
                Portrait(face: drawn.face, size: 22)
            }
            .widgetURL(drawn.open)
            .keylineTint(asks == nil ? Tint.green : Tint.orange)
        }
    }
}
