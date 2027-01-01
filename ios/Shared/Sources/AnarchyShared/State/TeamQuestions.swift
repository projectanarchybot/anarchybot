// What the pages of the bots, of the month, of the accounts and of the people ask, each under the name its
// answer is kept by.

extension Questions {
    public static func usage(_ month: String, offset: Int) -> Question<MonthUsage> {
        Question("usage:\(month)", field: "usage") { _ in .usage(month: month, offset: offset) }
    }

    public static var accountLimits: Question<[AccountLimit]> {
        Question("accountLimits", field: "accountLimits") { _ in .accountLimits() }
    }

    public static var people: Question<People> {
        Question("people", field: "people") { _ in .people() }
    }

    /// What the person divides with who lives with them.
    public static var shares: Question<[String]> {
        Question("shares", field: "shares") { _ in .shares() }
    }

    public static func profile(_ agentId: String) -> Question<Value> {
        Question("profile:\(agentId)", field: "profile") { _ in .profile(agentId) }
    }

    public static func retiring(_ agentId: String) -> Question<Retiring> {
        Question("retiring:\(agentId)", field: "retiring") { _ in .retiring(agentId) }
    }

    /// How the assistant talks with the person who asks.
    public static var persona: Question<Value> {
        Question("persona", field: "persona") { _ in .persona() }
    }

    public static var skills: Question<SkillsOverview> {
        Question("skills", field: "skills") { _ in .skills() }
    }
}

extension Questions {
    public static var storeSettings: Question<StoreSettings> {
        Question(
            "storeSettings", field: "settings",
            shows: ["finishSignIn", "linkService", "setServiceLevels", "unlinkService"]
        ) { _ in .settings() }
    }

    public static var readyBots: Question<[ReadyBot]> {
        Question("readyBots", field: "readyBots") { _ in .readyBots() }
    }
}
