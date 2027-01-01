// The buttons of the widgets: each does its thing once, without opening the app, and only unlocked.
import AnarchyShared
import AppIntents
import WidgetKit

struct PressIntent: AppIntent {
    static let title: LocalizedStringResource = "app_widgetName_tasks"
    static let isDiscoverable = false
    static let authenticationPolicy = IntentAuthenticationPolicy.requiresAuthentication

    @Parameter(title: "app_server") var server: String
    @Parameter(title: "app_server") var person: String
    /// The act, as it is written.
    @Parameter(title: "app_server") var act: String

    init() {}

    init(server: String, person: String, act: Act) {
        self.server = server
        self.person = person
        self.act = (try? JSONEncoder().encode(act)).map { String(decoding: $0, as: UTF8.self) } ?? ""
    }

    func perform() async throws -> some IntentResult {
        // An act is of one server and one person: after leaving, or entering another, it says nothing.
        guard let shelf, Keeper.kept()?.key == server, shelf.snapshot?.team.me == person,
            let pressed = try? JSONDecoder().decode(Act.self, from: Data(act.utf8))
        else { return .result() }
        let made = Int64(Date().timeIntervalSince1970 * 1000)
        shelf.press(Pending(server: server, person: person, act: pressed, made: made))
        // What was pressed shows before the server answers.
        WidgetCenter.shared.reloadAllTimelines()
        await lookAfresh([])
        WidgetCenter.shared.reloadAllTimelines()
        return .result()
    }
}

/// A call, which only this button may ask for: no address does.
struct CallBotIntent: AppIntent {
    static let title: LocalizedStringResource = "call_phone"
    static let isDiscoverable = false
    static let openAppWhenRun = true

    @Parameter(title: "app_server") var bot: String

    init() {}

    init(bot: String) {
        self.bot = bot
    }

    func perform() async throws -> some IntentResult {
        await askFor("#/nova/\(bot)/ligar")
        return .result()
    }
}

/// Where the app finds the place a button or a shortcut asked it to open; no address of outside writes it.
let placeAsked = "placeAsked"

extension Notification.Name {
    static let placeAsked = Notification.Name("anarchy.placeAsked")
}

@MainActor
func askFor(_ place: String) {
    UserDefaults.standard.set(place, forKey: placeAsked)
    NotificationCenter.default.post(name: .placeAsked, object: nil)
}
