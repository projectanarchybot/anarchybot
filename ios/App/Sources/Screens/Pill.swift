// What a bot is doing in this conversation, in the black pill of the web, and the line said without a server.
import AnarchyShared
import SwiftUI

extension Session {
    /// What can be done from the pill: stop who is at work, go on with who stopped.
    func stopOrResume(_ conversationId: String, _ activity: Activity) {
        if activity.state == "stopped" || activity.state == "failed" {
            resume(conversationId, agentId: activity.agentId)
        } else {
            stopAnswer(conversationId, agentId: activity.agentId)
        }
    }
}

private let turn = 2.4

/// The light that turns around who is working, of which only the rim shows (web/src/ui/Light.svelte).
struct Lit: ViewModifier {
    @Environment(\.accessibilityReduceMotion) var still
    /// Without one, the ends are round.
    var radius: Double?

    func body(content: Content) -> some View {
        content
            .padding(2)
            .background {
                TimelineView(.animation(paused: still)) { time in
                    let part = (time.date.timeIntervalSinceReferenceDate / turn).truncatingRemainder(dividingBy: 1)
                    (radius.map { AnyShape(RoundedRectangle(cornerRadius: $0)) } ?? AnyShape(Capsule()))
                        .fill(AngularGradient(stops: turningStops, center: .center, angle: .degrees(part * 360)))
                }
                .shadow(color: turningStops[turningStops.count / 2].color.opacity(0.4), radius: 8)
                .accessibilityHidden(true)
            }
    }
}

struct Pill: View {
    @Environment(\.words) var words
    let agent: Agent
    let activity: Activity
    let act: () -> Void

    var body: some View {
        if let title {
            // Only who is working right now has the light around.
            if activity.state == "working" {
                said(title).modifier(Lit())
            } else {
                said(title)
            }
        }
    }

    private func said(_ title: String) -> some View {
        HStack(spacing: 12) {
            BotFace(
                shape: agent.shape, tone: tone(agent.color), size: 40,
                state: activity.state == "working" ? .working : nil)
            VStack(alignment: .leading, spacing: 0) {
                Text(title).letters(Letters.s15, .semibold).foregroundStyle(.white).lineLimit(2)
                if let message = activity.message {
                    Text(message).letters(Letters.s13).foregroundStyle(Tint.pillMuted).lineLimit(2)
                }
            }
            .frame(maxWidth: .infinity, alignment: .leading)
            actions
        }
        .padding(8)
        .background(Tint.pill, in: Capsule())
        .accessibilityElement(children: .contain)
        .onChange(of: title, initial: true) { AccessibilityNotification.Announcement(title).post() }
    }

    private var title: String? { words.atWork(agent.name, activity) }

    @ViewBuilder
    private var actions: some View {
        switch activity.state {
        case "working":
            if let since = activity.since { Watch(since: since).letters(Letters.s16).foregroundStyle(Tint.pillGreen) }
            stop
        case "queued": stop
        case "stopped": PillButton(text: words.pill_resume, fill: .strong, height: 40, action: act)
        case "failed": PillButton(text: words.pill_retry, fill: .strong, height: 40, action: act)
        default: EmptyView()
        }
    }

    /// A red square in a ring, which VoiceOver reads by its label.
    private var stop: some View {
        Button(action: act) {
            RoundedRectangle(cornerRadius: 3)
                .fill(Tint.pillRed)
                .frame(width: 14, height: 14)
                .frame(width: 48, height: 48)
                .overlay(Circle().strokeBorder(Tint.pillRed, lineWidth: 2))
                .contentShape(Circle())
        }
        .buttonStyle(.plain)
        .accessibilityLabel(words.pill_stop(agent.name))
        .accessibilityIdentifier("stopPill")
    }
}

extension Words {
    /// What a bot is doing now, said in one line.
    func atWork(_ name: String, _ activity: Activity) -> String? {
        switch activity.state {
        case "working":
            if let step = activity.step {
                let doing = self.doing(step)
                return pill_doing(name, doing.prefix(1).lowercased() + doing.dropFirst())
            }
            return activity.writing ? pill_writing(name) : pill_thinking(name)
        case "queued": return pill_queued(name)
        case "waiting": return pill_waiting(name)
        case "stopped": return pill_stopped(name)
        case "failed": return pill_failed(name)
        case "paused": return pill_paused(name)
        case "limit": return pill_limit(name)
        default: return nil
        }
    }
}

/// Since when, counting.
struct Watch: View {
    let since: Int64

    var body: some View {
        TimelineView(.periodic(from: .now, by: 1)) { _ in
            Text(stopwatch(now() - since))
        }
    }
}

/// Said while the server is not there: what is written waits, and a touch tries at once.
struct Offline: View {
    @Environment(\.words) var words
    @Environment(\.pages) var pages
    let graph: Graph
    var retry = true

    var body: some View {
        if case .offline = graph.team.link {
            // Out because it is starting again: said as it is, and not as a fault.
            let coming = graph.team.workspace?.restarting
            HStack(spacing: 8) {
                Text(said(coming))
                    .letters(Letters.s13)
                    .foregroundStyle(Tint.orangeInk)
                    .frame(maxWidth: .infinity, alignment: .leading)
                if retry {
                    PillButton(text: coming == nil ? words.pill_retry : pages.care_restart_tryNow, height: 36) {
                        graph.tell { $0.retryNow() }
                    }
                }
            }
            .padding(12)
            .background(Tint.orangeSoft, in: RoundedRectangle(cornerRadius: 14))
            .accessibilityElement(children: .contain)
            .accessibilityIdentifier("offline")
        }
    }

    private func said(_ coming: Restarting?) -> String {
        guard let coming else { return words.pill_offline }
        let what = coming.update ? pages.care_restart_updating : pages.care_restart_restarting
        return "\(what). \(pages.care_restart_usually)"
    }
}
