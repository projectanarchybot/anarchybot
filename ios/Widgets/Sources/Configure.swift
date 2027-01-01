// What each widget asks the person: which bot, whether the words of a request show and whether money does.
// No bot is ever chosen for them.
import AnarchyShared
import AppIntents
import WidgetKit

/// "Todos", where all may be chosen.
private func everyBot() -> [BotEntity] {
    guard let snapshot = shelf?.snapshot else { return [] }
    let said = words(for: snapshot.language)
    return [BotEntity(id: "\(snapshot.server)|\(snapshot.team.me)|\(allBots)", name: said.app_allBots)]
}

struct BotOrAllQuery: EntityQuery {
    func entities(for identifiers: [String]) async throws -> [BotOrAll] {
        (everyBot() + botsKept()).filter { identifiers.contains($0.id) }.map(BotOrAll.init)
    }

    func suggestedEntities() async throws -> [BotOrAll] { (everyBot() + botsKept()).map(BotOrAll.init) }
}

/// The same bots, with "Todos" before them.
struct BotOrAll: AppEntity {
    static let typeDisplayRepresentation: TypeDisplayRepresentation = "app_widgetName_bot"
    static let defaultQuery = BotOrAllQuery()

    let bot: BotEntity
    var id: String { bot.id }
    var displayRepresentation: DisplayRepresentation { bot.displayRepresentation }

    init(_ bot: BotEntity) {
        self.bot = bot
    }
}

/// What a widget was set to.
protocol Picks: WidgetConfigurationIntent {
    var picked: (bot: String?, text: Bool, money: Bool) { get }
}

/// The choice, of the server and the person it was made for; nothing before the person made one.
func choice(_ picks: some Picks, _ glance: Glance, _ snapshot: Snapshot) -> Picked? {
    guard glance.asks else { return nil }
    let (bot, text, money) = picks.picked
    if let bot {
        let parts = bot.split(separator: "|", omittingEmptySubsequences: false).map(String.init)
        guard parts.count == 3 else { return nil }
        return Picked(server: parts[0], person: parts[1], bot: parts[2], text: text, money: money)
    }
    // Where there is no bot to choose, what it shows as it comes is the choice.
    if glance.chooses != .none { return nil }
    return Picked(server: snapshot.server, person: snapshot.team.me, text: text, money: money)
}

struct NothingIntent: Picks {
    static let title: LocalizedStringResource = "app_widgetName_tasks"
    var picked: (bot: String?, text: Bool, money: Bool) { (nil, true, false) }
}

struct BotIntent: Picks {
    static let title: LocalizedStringResource = "app_widgetName_bot"
    @Parameter(title: "app_whichBot") var bot: BotEntity?
    var picked: (bot: String?, text: Bool, money: Bool) { (bot?.id, true, false) }
}

struct RequestsIntent: Picks {
    static let title: LocalizedStringResource = "app_widgetName_waiting"
    @Parameter(title: "app_whichBot") var bot: BotOrAll?
    @Parameter(title: "app_requestText", default: true) var text: Bool
    var picked: (bot: String?, text: Bool, money: Bool) { (bot?.id, text, false) }
}

struct MoneyIntent: Picks {
    static let title: LocalizedStringResource = "app_widgetName_money"
    @Parameter(title: "app_moneyShown", default: false) var money: Bool
    var picked: (bot: String?, text: Bool, money: Bool) { (nil, true, money) }
}
