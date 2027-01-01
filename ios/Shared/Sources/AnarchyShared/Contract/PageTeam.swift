// What the pages of the bots, of the month, of the accounts and of the people read and ask of the server.
// As web/src/lib/protocol.ts, with only what the app shows.

/// Every command of these pages.
let teamCommandsSent = [
    "usage", "accountLimits", "useAccount", "people", "invite", "inviteLink", "removeInvite", "setRole",
    "removePerson", "rename", "shares", "setShare", "profile", "updateAgent", "removeAgent", "pause", "retiring",
    "retire", "unretire", "persona", "setPersona", "skills",
]

public struct AgentUsage: Codable, Sendable, Equatable {
    public var agentId: String
    @Lenient public var turns: Int = 0
    @Lenient public var spentUsd: Double = 0
    @Lenient public var estimated: Bool = false
    /// Some of it ran on a model whose cost is not known, which `spentUsd` leaves out.
    @Lenient public var unpriced: Bool = false
    public var limitUsd: Double?
}

/// `source` is `conversation`, `unattended` or `team`.
public struct SourceUsage: Codable, Sendable, Equatable {
    public var source: String
    @Lenient public var spentUsd: Double = 0
    @Lenient public var estimated: Bool = false
}

/// A month where the person is; `days` is what was spent in each.
public struct MonthUsage: Codable, Sendable, Equatable {
    @Lenient public var spentUsd: Double = 0
    @Lenient public var estimated: Bool = false
    public var limitUsd: Double?
    @Lenient public var days: [Double] = []
    @Lenient public var agents: [AgentUsage] = []
    @Lenient public var sources: [SourceUsage] = []
}

/// A usage window of an account. What is absent is unknown.
public struct LimitWindow: Codable, Sendable, Equatable {
    public var name: String?
    public var minutes: Int?
    public var usedPercent: Double?
    public var resetsAt: Int64?
    @Lenient public var seenAt: Int64 = 0
    public var runsOutAt: Int64?
}

/// `state` is `fine`, `signedOut`, `unknown` or `limited`, until `until` when that is known.
public struct AccountLimit: Codable, Sendable, Equatable, Identifiable {
    public var id: String
    public var engine: String?
    @Lenient public var name: String = ""
    /// Where a service of models answers, which tells whose it is.
    public var address: String?
    public var plan: String?
    @Lenient public var inUse: Bool = false
    @Lenient public var included: Bool = false
    @Lenient public var windows: [LimitWindow] = []
    @Lenient public var stale: Bool = false
    public var keyEnd: String?
    public var spentUsd: Double?
    @Lenient public var estimated: Bool = false
    @Lenient public var state: String = ""
    public var until: Int64?
}

/// With `places` over one it is a link for several, `used` of which came in.
public struct Invitation: Codable, Sendable, Equatable, Identifiable {
    public var id: String
    @Lenient public var label: String = ""
    @Lenient public var role: String = ""
    @Lenient public var endsAt: Int64 = 0
    @Lenient public var places: Int = 0
    @Lenient public var used: Int = 0
}

public struct NamedRole: Codable, Sendable, Equatable, Identifiable {
    public var id: String
    @Lenient public var name: String = ""
    @Lenient public var role: String = ""
    /// Whether it authorizes requests and spending.
    @Lenient public var answers: Bool = false
    /// The bots it may use; absent: all of them.
    public var bots: [String]?

    public init(id: String, name: String, role: String, answers: Bool, bots: [String]? = nil) {
        self.id = id
        self.name = name
        self.role = role
        self.answers = answers
        self.bots = bots
    }
}

/// `public` says whether a link works on other computers.
public struct People: Codable, Sendable, Equatable {
    @Lenient public var you: String = ""
    @Lenient public var people: [Person] = []
    @Lenient public var invitations: [Invitation] = []
    @Lenient public var roles: [NamedRole] = []
    @Lenient public var `public`: Bool = false
}

public struct Heir: Codable, Sendable, Equatable {
    public var agentId: String
}

/// What retiring a bot would leave to another.
public struct Retiring: Codable, Sendable, Equatable {
    @Lenient public var heirs: [Heir] = []
    @Lenient public var routines: Int = 0
}

public struct SkillLine: Codable, Sendable, Equatable, Identifiable {
    public var id: String
    @Lenient public var name: String = ""
    @Lenient public var about: String = ""
    @Lenient public var icon: String = ""
    @Lenient public var color: String = ""
}

public struct SkillsOverview: Codable, Sendable, Equatable {
    @Lenient public var skills: [SkillLine] = []
}

private func team(_ type: String, _ fields: [String: Value?] = [:]) -> Command {
    Command(type: type, fields: fields.compactMapValues { $0 })
}

extension Command {
    /// What a month, `YYYY-MM`, consumed; `offset` is how far the clock is ahead of UTC, in minutes.
    static func usage(month: String, offset: Int) -> Command {
        team("usage", ["month": .text(month), "offset": .number(Int64(offset))])
    }

    static func accountLimits() -> Command { team("accountLimits") }

    public static func useAccount(_ id: String) -> Command { team("useAccount", ["id": .text(id)]) }

    static func people() -> Command { team("people") }

    static func shares() -> Command { team("shares") }

    public static func setShare(_ share: String, on: Bool) -> Command {
        team("setShare", ["share": .text(share), "on": .flag(on)])
    }

    /// With `places` and `endsAt`, a link for that many people.
    public static func invite(_ label: String, role: String, places: Int? = nil, endsAt: Int64? = nil) -> Command {
        team(
            "invite",
            [
                "label": .text(label), "role": .text(role), "places": places.map { .number(Int64($0)) },
                "endsAt": endsAt.map(Value.number),
            ])
    }

    public static func inviteLink(_ id: String) -> Command { team("inviteLink", ["id": .text(id)]) }

    public static func removeInvite(_ id: String) -> Command { team("removeInvite", ["id": .text(id)]) }

    public static func setRole(_ id: String, role: String, roleId: String? = nil) -> Command {
        team("setRole", ["id": .text(id), "role": .text(role), "roleId": roleId.map(Value.text)])
    }

    public static func removePerson(_ id: String) -> Command { team("removePerson", ["id": .text(id)]) }

    /// The name of who asks.
    public static func rename(_ name: String) -> Command { team("rename", ["name": .text(name)]) }

    static func profile(_ agentId: String) -> Command { team("profile", ["agentId": .text(agentId)]) }

    /// The whole of the bot, as it came with only what was changed, so that nothing is lost.
    public static func updateAgent(_ agentId: String, _ profile: Value) -> Command {
        team("updateAgent", ["agentId": .text(agentId), "profile": profile])
    }

    public static func removeAgent(_ agentId: String) -> Command { team("removeAgent", ["agentId": .text(agentId)]) }

    /// Until when they start nothing; without it, the pause ends.
    public static func pause(_ agentIds: [String], until: Int64?) -> Command {
        team("pause", ["agentIds": .list(agentIds.map(Value.text)), "until": until.map(Value.number)])
    }

    static func retiring(_ agentId: String) -> Command { team("retiring", ["agentId": .text(agentId)]) }

    /// Without an heir its routines are turned off.
    public static func retire(_ agentId: String, heir: String?) -> Command {
        team("retire", ["agentId": .text(agentId), "heir": heir.map(Value.text)])
    }

    public static func unretire(_ agentId: String) -> Command { team("unretire", ["agentId": .text(agentId)]) }

    static func persona() -> Command { team("persona") }

    public static func setPersona(_ persona: Value) -> Command { team("setPersona", ["persona": persona]) }

    static func skills() -> Command { team("skills") }
}
