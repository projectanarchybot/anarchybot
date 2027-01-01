// The notices of the system, made on the device: what each says and what can be answered from it. Nothing of
// a message goes to anyone else. A deliverer of Apple's, when the program has one, would end here.
import AnarchyShared
import BackgroundTasks
import UserNotifications

private let requests = "request"
private let refuse = "refuse"
private let allow = "once"

/// Those answered by a yes or a no from where one is. The others are read or done in the app.
private let fromANotice: Set = ["read", "search", "edit", "command", "web", "tool", "ask", "press", "fill"]

@MainActor
enum Notices {
    /// The name the system knows the look for new things by; also in the Info.plist.
    nonisolated static let look = "anarchy.look"
    /// Where a notice keeps the request its buttons answer.
    nonisolated static let approvalKey = "approval"

    private static var center: UNUserNotificationCenter { .current() }

    static func allowed() async -> Bool {
        (try? await center.requestAuthorization(options: [.alert, .sound])) == true
    }

    static func lookLater() {
        try? BGTaskScheduler.shared.submit(BGAppRefreshTaskRequest(identifier: look))
    }

    static func forget() {
        center.removeAllDeliveredNotifications()
        center.removeAllPendingNotificationRequests()
        BGTaskScheduler.shared.cancelAllTaskRequests()
    }

    /// The identifier of the notice of a backup asked for, the tag the server pushes it with.
    private static let copyNotice = "copy-asked"

    /// Who waits to be let in: the notice asks in the app.
    private static let doorNotice = "door-"

    static func cancel(_ conversationId: String) {
        center.removeDeliveredNotifications(withIdentifiers: [conversationId])
    }

    private static func show(
        _ conversationId: String, _ title: String, _ body: String, approval: String?, _ words: any Words
    ) {
        let content = UNMutableNotificationContent()
        content.title = title
        content.body = body
        content.sound = .default
        if let approval {
            content.categoryIdentifier = requests
            content.userInfo = [approvalKey: approval]
            // The words of the buttons are of the language of now.
            let buttons = [(refuse, words.refuse), (allow, words.authorize)].map {
                UNNotificationAction(identifier: $0.0, title: $0.1, options: [.authenticationRequired])
            }
            center.setNotificationCategories([
                UNNotificationCategory(identifier: requests, actions: buttons, intentIdentifiers: [])
            ])
        }
        // Two notices of a conversation take each other's place.
        center.add(UNNotificationRequest(identifier: conversationId, content: content, trigger: nil))
    }

    /// A request that was not there, and a bot that was at work and is not.
    static func tell(_ before: TeamState, _ now: TeamState, _ words: any Words) {
        guard let old = before.workspace, let new = now.workspace, old != new else { return }
        let asked = Set(old.requests.map(\.approval.id))
        for one in new.requests where !asked.contains(one.approval.id) {
            let approval = one.approval
            show(
                one.conversationId,
                words.wants(now.agent(one.agentId).name, words.requestNames[approval.kind] ?? approval.kind),
                approval.command ?? approval.target,
                approval: fromANotice.contains(approval.kind) ? approval.id : nil, words)
        }
        let copy = new.anywhere?.copyAsked
        if copy == nil, old.anywhere?.copyAsked != nil {
            cancel(copyNotice)
        } else if let copy, copy.id != old.anywhere?.copyAsked?.id, now.owns {
            let pages = pageWords(for: words.language)
            show(copyNotice, pages.restore_askTitle, pages.restore_askText(copy.label), approval: nil, words)
        }
        let came = Set(old.anywhere?.arrivals.map(\.id) ?? [])
        let waiting = new.anywhere?.arrivals ?? []
        for one in waiting where !came.contains(one.id) && now.owns {
            let pages = pageWords(for: words.language)
            show(doorNotice + one.id, pages.arrival_title, pages.deviceKind(one), approval: nil, words)
        }
        for id in came.subtracting(waiting.map(\.id)) { cancel(doorNotice + id) }
        let stillAsked = Set(new.requests.map(\.conversationId))
        for one in old.requests where !stillAsked.contains(one.conversationId) { cancel(one.conversationId) }
        let working = Set(
            new.live.filter { $0.activity.state == "working" }.map { [$0.conversationId, $0.activity.agentId] })
        for one in old.live
        where one.activity.state == "working" && !working.contains([one.conversationId, one.activity.agentId])
            && !stillAsked.contains(one.conversationId)
        {
            show(
                one.conversationId, now.agent(one.activity.agentId).name, words.botState["done"] ?? "", approval: nil,
                words)
        }
    }

    /// A notice was touched: its button answers the request, and the notice itself opens the conversation.
    static func touched(_ conversationId: String, action: String, approvalId: String?) async {
        let graph = Graph.shared
        await graph.begin()
        guard action == refuse || action == allow, let approvalId else {
            let home = conversationId == copyNotice || conversationId.hasPrefix(doorNotice)
            graph.asked = .some(home ? "#/" : "#/conversa/\(conversationId)")
            return
        }
        guard let session = graph.session else { return }
        let letGo = graph.hold()
        let answered = Task { await session.answer(approvalId, action) }
        // Not taken, or no answer in time: the app says how it stands.
        let late = Task {
            guard (try? await Task.sleep(for: .seconds(8))) != nil else { return }
            show(conversationId, graph.words.app_openNotice, graph.words.unreachable, approval: nil, graph.words)
        }
        let reason = await answered.value
        late.cancel()
        if let reason {
            let why = graph.words.refusal[reason] ?? reason
            show(conversationId, graph.words.app_openNotice, why, approval: nil, graph.words)
        } else {
            cancel(conversationId)
        }
        letGo()
    }
}
