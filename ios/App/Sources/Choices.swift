// What the person chose on this device, apart from the entry.
import Foundation
import Observation

@MainActor @Observable
final class Choices {
    private let kept = UserDefaults.standard

    var theme = UserDefaults.standard.string(forKey: "theme") ?? "system" {
        didSet { kept.set(theme, forKey: "theme") }
    }

    var chosenLanguage = UserDefaults.standard.string(forKey: "language") {
        didSet { kept.set(chosenLanguage, forKey: "language") }
    }

    var notices = UserDefaults.standard.bool(forKey: "notices") {
        didSet { kept.set(notices, forKey: "notices") }
    }

    /// The screen is closed until the person shows who they are.
    var lock = UserDefaults.standard.bool(forKey: "lock") {
        didSet { kept.set(lock, forKey: "lock") }
    }

    /// The calendars this device does not show.
    var unshown = Set(UserDefaults.standard.stringArray(forKey: "unshown") ?? []) {
        didSet { kept.set(unshown.sorted(), forKey: "unshown") }
    }

    var language: String { chosenLanguage ?? Locale.preferredLanguages.first ?? "en" }

    /// A look the server asks this device to take.
    func take(_ setting: String, _ value: String) {
        switch setting {
        case "theme": theme = value
        case "language": chosenLanguage = value
        default: break
        }
    }
}
