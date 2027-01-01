// What the app offers to Shortcuts and to Siri. Whoever runs one says which bot; none is chosen for them.
import AnarchyShared
import AppIntents
import WidgetKit

struct TalkIntent: AppIntent {
    static let title: LocalizedStringResource = "app_talkToBot"
    static let openAppWhenRun = true

    @Parameter(title: "app_whichBot") var bot: BotEntity

    @MainActor
    func perform() async throws -> some IntentResult {
        if let id = bot.bot { askFor("#/nova/\(id)/falar") }
        return .result()
    }
}

struct NewConversationIntent: AppIntent {
    static let title: LocalizedStringResource = "newConversation"
    static let openAppWhenRun = true

    @Parameter(title: "app_whichBot") var bot: BotEntity

    @MainActor
    func perform() async throws -> some IntentResult {
        if let id = bot.bot { askFor("#/nova/\(id)") }
        return .result()
    }
}

/// Written and not sent: the person reads it before it goes.
struct NoteSpendingIntent: AppIntent {
    static let title: LocalizedStringResource = "app_noteSpending"
    static let openAppWhenRun = true

    @Parameter(title: "app_whichBot") var bot: BotEntity
    @Parameter(title: "app_whatSpent") var spent: String

    @MainActor
    func perform() async throws -> some IntentResult {
        if let id = bot.bot { askFor("#/nova/\(id)/gasto/\(spent)") }
        return .result()
    }
}

struct PutOnListIntent: AppIntent {
    static let title: LocalizedStringResource = "app_addToList"
    static let authenticationPolicy = IntentAuthenticationPolicy.requiresAuthentication

    @Parameter(title: "app_whatToPut") var said: String

    func perform() async throws -> some IntentResult {
        guard let shelf, let server = Keeper.kept()?.key, let snapshot = shelf.snapshot,
            snapshot.server == server
        else { return .result() }
        let entries = shelf.fetched.items["entry"] ?? []
        let act = Act.listed(said, on: entries, words(for: snapshot.language))
        guard !act.title.isEmpty else { return .result() }
        let made = Int64(Date().timeIntervalSince1970 * 1000)
        shelf.press(Pending(server: server, person: snapshot.team.me, act: act, made: made))
        await lookAfresh([.shopping])
        WidgetCenter.shared.reloadAllTimelines()
        return .result()
    }
}

struct SeeWaitingIntent: AppIntent {
    static let title: LocalizedStringResource = "app_seeWaiting"
    static let openAppWhenRun = true

    @MainActor
    func perform() async throws -> some IntentResult {
        askFor("#/pedidos")
        return .result()
    }
}

struct AnarchyShortcuts: AppShortcutsProvider {
    static var appShortcuts: [AppShortcut] {
        AppShortcut(
            intent: TalkIntent(), phrases: ["Talk to a bot in \(.applicationName)"],
            shortTitle: "app_talkToBot", systemImageName: "mic")
        AppShortcut(
            intent: NewConversationIntent(), phrases: ["New conversation in \(.applicationName)"],
            shortTitle: "newConversation", systemImageName: "square.and.pencil")
        AppShortcut(
            intent: PutOnListIntent(), phrases: ["Add to the list in \(.applicationName)"],
            shortTitle: "app_addToList", systemImageName: "cart")
        AppShortcut(
            intent: NoteSpendingIntent(), phrases: ["Note a spending in \(.applicationName)"],
            shortTitle: "app_noteSpending", systemImageName: "creditcard")
        AppShortcut(
            intent: SeeWaitingIntent(), phrases: ["See what waits for you in \(.applicationName)"],
            shortTitle: "app_seeWaiting", systemImageName: "hand.raised")
    }
}
