// The bots of the server as the system offers them to choose. No bot is ever chosen for the person.
import AnarchyShared
import AppIntents

/// A bot of one server, as a widget or a shortcut keeps it: `server|person|bot`.
struct BotEntity: AppEntity {
    static let typeDisplayRepresentation: TypeDisplayRepresentation = "app_widgetName_bot"
    static let defaultQuery = BotQuery()

    let id: String
    let name: String

    var displayRepresentation: DisplayRepresentation { DisplayRepresentation(title: "\(name)") }

    /// Server, person and bot; nothing when it is not of this server and person any more.
    var bot: String? {
        let parts = id.split(separator: "|", omittingEmptySubsequences: false).map(String.init)
        guard let snapshot = shelf?.snapshot, parts.count == 3, parts[0] == snapshot.server,
            parts[1] == snapshot.team.me
        else { return nil }
        return parts[2]
    }
}

func botsKept() -> [BotEntity] {
    guard let snapshot = shelf?.snapshot else { return [] }
    let team = snapshot.team
    return team.bots.map { BotEntity(id: "\(snapshot.server)|\(team.me)|\($0.id)", name: $0.name) }
}

struct BotQuery: EntityQuery {
    func entities(for identifiers: [String]) async throws -> [BotEntity] {
        botsKept().filter { identifiers.contains($0.id) }
    }

    func suggestedEntities() async throws -> [BotEntity] { botsKept() }
}
