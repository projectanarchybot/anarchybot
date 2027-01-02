// What looking after the server and the providers of AI asks of it (web/src/care, web/src/settings). The names
// are those of `Command` in crates/server/src/wire.rs, which a test holds this against.
import Foundation

/// Every command of these screens.
let careCommandsSent = [
    "checkup", "space", "cleanSpace", "happened", "fix", "fixing", "copies", "backUp", "downloadCopy",
    "removeServer", "giveUpRemoval", "moments", "ahead", "goBack", "general", "lookProgram", "updateProgram",
    "setBotsPaused", "postponeRestart", "accountEnter", "accountEntry", "accountCode", "accountStop",
    "accountLeave", "tools", "installTool", "updateTool", "stopInstalling", "setLimit", "setDayLimit",
    "endSession", "endLink", "shareLocation", "confirmPerson", "restart", "setSelfUpdate", "setTimeZone",
    "setServerName", "careAlone", "setCareAlone", "toolsInDay", "setToolsInDay", "setUpdates",
]

/// For the owners, while the server is being removed. `at` is when the erasing starts, absent while the backup
/// is made.
public struct Removing: Codable, Sendable, Equatable {
    public var at: Int64?
    @Lenient public var download: Bool = false
    @Lenient public var erasing: Bool = false
    @Lenient public var programGoes: Bool = false
}

/// Set while the program is about to start again.
public struct Restarting: Codable, Sendable, Equatable {
    public var at: Int64
    @Lenient public var update: Bool = false
}

/// For an hour after the server was out.
public struct WasOut: Codable, Sendable, Equatable {
    public var from: Int64
    public var at: Int64
    public var why: String?
}

public struct Checkup: Decodable, Sendable, Equatable {
    @Lenient public var problems: [Value] = []
}

public struct Space: Codable, Sendable, Equatable {
    @Lenient public var total: Int64 = 0
    @Lenient public var used: Int64 = 0
    /// What can be had again.
    @Lenient public var cleanable: Int64 = 0
}

/// `state` is `fine`, `fixed` or `needs`, and only the last one says `why`.
public struct FixFound: Codable, Sendable, Equatable {
    public var part: String
    public var state: String
    public var why: String?

    public init(part: String, state: String, why: String? = nil) {
        self.part = part
        self.state = state
        self.why = why
    }
}

/// The looking that goes on, or how the last one ended.
public struct Fixing: Codable, Sendable, Equatable {
    @Lenient public var running: Bool = false
    public var now: String?
    @Lenient public var found: [FixFound] = []
}

/// One thing that happened to the server: `what` says which of the others it holds.
public struct ServerMark: Codable, Sendable, Equatable {
    public var what: String
    @Lenient public var at: Int64 = 0
    @Lenient public var from: Int64 = 0
    @Lenient public var to: Int64 = 0
    public var why: String?
    @Lenient public var version: String = ""
    @Lenient public var newer: Bool = false
    @Lenient public var bytes: Int64 = 0
    @Lenient public var part: String = ""
    @Lenient public var server: String = ""
}

public struct Happened: Codable, Sendable, Equatable {
    @Lenient public var marks: [ServerMark] = []
}

public struct GoneBack: Codable, Sendable, Equatable {
    @Lenient public var version: String = ""
}

/// The part of how the program stands that the card shows.
public struct ServerProgram: Codable, Sendable, Equatable {
    @Lenient public var version: String = ""
    public var latest: String?
    public var lookedAt: Int64?
    /// Its image is changed where it is run.
    @Lenient public var contained: Bool = false
    public var busy: String?
    public var problem: String?
    public var wentBack: GoneBack?
    @Lenient public var selfUpdate: Bool = false
    /// A package of the system installed it: only whoever installs it there changes it.
    @Lenient public var packaged: Bool = false
    @Lenient public var atNight: Bool = false
    @Lenient public var test: Bool = false

    /// A newer version, apart from the one that was just gone back from, which is no news.
    public var newer: String? { latest == wentBack?.version ? nil : latest }
}

/// The zone of the server: `fixed` when somebody chose one.
public struct ServerTime: Codable, Sendable, Equatable {
    public var fixed: String?
    public var zone: String?
}

/// A bot at work, which a restart waits for.
public struct AtWork: Codable, Sendable, Equatable {
    public var agentId: String
    @Lenient public var title: String = ""
}

public struct General: Codable, Sendable, Equatable {
    public var program: ServerProgram?
    public var time: ServerTime?
    @Lenient public var atWork: [AtWork] = []
    public var pace: WorkPace?
    @Lenient public var running: [RunningProgram] = []
}

/// What the server resolves by itself in the calm hour.
public struct CareAlone: Codable, Sendable, Equatable {
    @Lenient public var on: Bool = false
    @Lenient public var space: Bool = false
}

public struct ToolsInDay: Codable, Sendable, Equatable {
    @Lenient public var on: Bool = false
}

/// Whether the backups already go somewhere.
public struct CopiesSent: Codable, Sendable, Equatable {
    @Lenient public var sends: Bool = false
}

public struct CopyAddress: Codable, Sendable, Equatable {
    public var address: String
}

/// A moment worth going back to, as before something was erased.
public struct MomentPoint: Codable, Sendable, Equatable {
    public var at: Int64
    @Lenient public var name: String = ""
}

public struct Went: Codable, Sendable, Equatable {
    @Lenient public var failed: Bool = false
}

public struct Moments: Codable, Sendable, Equatable {
    @Lenient public var points: [MomentPoint] = []
    public var went: Went?
}

/// What going back to `at` leaves out, the first of it of when, and how many are using the server.
public struct Ahead: Codable, Sendable, Equatable {
    public var at: Int64
    @Lenient public var messages: Int = 0
    @Lenient public var files: Int = 0
    public var first: Int64?
    public var people: Int?
}

/// One of the backups kept. `before`: made on going back, of what there was then.
public struct KeptBackup: Codable, Sendable, Equatable {
    public var name: String
    public var at: Int64
    @Lenient public var bytes: Int64 = 0
    @Lenient public var before: Bool = false
}

/// `needsCode`: what removes the server takes the person saying again it is them.
public struct TerminalState: Codable, Sendable, Equatable {
    @Lenient public var needsCode: Bool = false
}

/// A device that is in; `by` is who it is of, absent for the owner.
public struct Device: Codable, Sendable, Equatable, Identifiable {
    public var id: String
    @Lenient public var name: String = ""
    @Lenient public var at: Int64 = 0
    @Lenient public var current: Bool = false
    public var by: String?
}

/// One of the accounts of Claude Code or Codex. `account` is how it answers: `login`, `key` or `included`.
public struct ProviderAccount: Codable, Sendable, Equatable, Identifiable {
    public var id: String
    public var engine: String
    @Lenient public var name: String = ""
    @Lenient public var chosen: Bool = false
    public var account: String?
    public var keyEnd: String?
    /// Absent where only API keys are taken.
    public var command: String?

    public init(
        id: String, engine: String, chosen: Bool = false, account: String? = nil, keyEnd: String? = nil,
        command: String? = nil
    ) {
        self.id = id
        self.engine = engine
        self.chosen = chosen
        self.account = account
        self.keyEnd = keyEnd
        self.command = command
    }
}

/// How signing an account in goes. `step`: `starting`, `waiting`, `checking`, `done` or `failed`.
public struct AccountEntry: Codable, Sendable, Equatable {
    public var id: String
    public var step: String
    /// The page of the maker where the person signs in.
    public var address: String?
    /// What the person types on that page, of Codex and of another tool.
    public var code: String?
    public var failure: String?
    /// The page already has the code, by its address.
    @Lenient public var codeCarried: Bool = false
    /// Where the person turns on what their account refused.
    public var setting: String?
}

/// The installation that runs. `step`: `download`, `wait` or `check`.
public struct Installation: Codable, Sendable, Equatable {
    public var id: String
    @Lenient public var done: Int64 = 0
    public var total: Int64?
    @Lenient public var step: String = ""
    public var failed: String?

    public init(id: String, done: Int64 = 0, total: Int64? = nil, step: String = "download") {
        self.id = id
        self.done = done
        self.total = total
        self.step = step
    }

    /// From 0 to 100.
    public var percent: Int {
        guard let total, total > 0 else { return 0 }
        return Int(100 * done / total)
    }
}

/// A newer version of one of the two programs.
public struct NewerProgram: Codable, Sendable, Equatable {
    public var engine: String
    public var newer: String
}

/// The part of how the tools stand that the accounts show.
public struct ProgramNews: Codable, Sendable, Equatable {
    public var installing: Installation?
    @Lenient public var programs: [NewerProgram] = []
}

extension Command {
    private static func care(_ type: String, _ fields: [String: Value?] = [:]) -> Command {
        Command(type: type, fields: fields.compactMapValues { $0 })
    }

    private static func of(_ type: String, _ id: String) -> Command { care(type, ["id": .text(id)]) }

    public static func checkup() -> Command { care("checkup") }
    public static func space() -> Command { care("space") }
    public static func cleanSpace() -> Command { care("cleanSpace") }
    public static func happened() -> Command { care("happened") }
    /// Starts to look at everything, unless that is going on.
    public static func fix() -> Command { care("fix") }
    public static func fixing() -> Command { care("fixing") }
    public static func copies() -> Command { care("copies") }
    public static func backUp() -> Command { care("backUp") }
    public static func downloadCopy() -> Command { care("downloadCopy") }
    public static func giveUpRemoval() -> Command { care("giveUpRemoval") }
    public static func moments() -> Command { care("moments") }
    public static func ahead(_ at: Int64) -> Command { care("ahead", ["at": .number(at)]) }
    /// Puts everything back as it was at `at`, and starts again.
    public static func goBack(_ at: Int64) -> Command { care("goBack", ["at": .number(at)]) }
    public static func general() -> Command { care("general") }
    public static func lookProgram() -> Command { care("lookProgram") }
    public static func updateProgram() -> Command { care("updateProgram") }
    public static func setBotsPaused(_ paused: Bool) -> Command { care("setBotsPaused", ["paused": .flag(paused)]) }
    public static func postponeRestart() -> Command { care("postponeRestart") }

    /// Without `atOnce` it waits for the bots to finish.
    public static func restart(atOnce: Bool) -> Command { care("restart", ["atOnce": .flag(atOnce)]) }
    public static func setSelfUpdate(_ on: Bool) -> Command { care("setSelfUpdate", ["on": .flag(on)]) }
    /// Without a zone the server follows its computer.
    public static func setTimeZone(_ zone: String?) -> Command { care("setTimeZone", ["zone": zone.map(Value.text)]) }
    /// With nothing written, the server goes back to the name of its computer.
    public static func setServerName(_ name: String) -> Command { care("setServerName", ["name": .text(name)]) }

    public static func setUpdates(atNight: Bool, test: Bool) -> Command {
        care("setUpdates", ["atNight": .flag(atNight), "test": .flag(test)])
    }

    public static func careAlone() -> Command { care("careAlone") }

    public static func setCareAlone(on: Bool, space: Bool) -> Command {
        care("setCareAlone", ["on": .flag(on), "space": .flag(space)])
    }

    public static func toolsInDay() -> Command { care("toolsInDay") }
    public static func setToolsInDay(_ on: Bool) -> Command { care("setToolsInDay", ["on": .flag(on)]) }

    /// Nothing is erased for five minutes, in which `giveUpRemoval` stops it. `code` is the confirmation of
    /// who it is, where one is asked for.
    public static func removeServer(_ name: String, copy: Bool, code: String? = nil) -> Command {
        care("removeServer", ["name": .text(name), "copy": .flag(copy), "code": code.map(Value.text)])
    }

    /// Where the site says again it is the person, for `action`.
    public static func confirmPerson(_ action: String) -> Command { care("confirmPerson", ["action": .text(action)]) }

    public static func accountEnter(_ id: String) -> Command { of("accountEnter", id) }
    public static func accountEntry(_ id: String) -> Command { of("accountEntry", id) }
    public static func accountStop(_ id: String) -> Command { of("accountStop", id) }
    public static func accountLeave(_ id: String) -> Command { of("accountLeave", id) }

    public static func accountCode(_ id: String, _ code: String) -> Command {
        care("accountCode", ["id": .text(id), "code": .text(code)])
    }

    /// How the programs stand. With `look`, newer versions are looked for.
    public static func tools(look: Bool) -> Command { care("tools", ["look": .flag(look)]) }
    /// `id` is `claude` or `codex` here: the programs that run the models.
    public static func installTool(_ id: String) -> Command { of("installTool", id) }
    public static func updateTool(_ id: String) -> Command { of("updateTool", id) }
    public static func stopInstalling() -> Command { care("stopInstalling") }

    /// Without an amount there is no limit.
    public static func setLimit(_ amount: Double?) -> Command {
        care("setLimit", ["limitUsd": amount.map(Value.decimal)])
    }

    public static func setDayLimit(_ amount: Double?) -> Command {
        care("setDayLimit", ["limitUsd": amount.map(Value.decimal)])
    }

    public static func endSession(_ id: String) -> Command { of("endSession", id) }
    /// The link printed when the server started stops entering.
    public static func endLink() -> Command { care("endLink") }

    /// Where the device is, for the request that asked.
    public static func shareLocation(_ approvalId: String, latitude: Double, longitude: Double) -> Command {
        care(
            "shareLocation",
            ["approvalId": .text(approvalId), "latitude": .decimal(latitude), "longitude": .decimal(longitude)])
    }
}
