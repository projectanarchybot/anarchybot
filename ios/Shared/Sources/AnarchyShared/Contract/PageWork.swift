// The record of who came in, the pace of the bots, the programs running and what is kept of the limit, as the
// settings show them. As web/src/lib/protocol.ts, with only what the app shows.
import Foundation

/// Every command of these screens.
let workCommandsSent = ["entries", "disownEntry", "setPace", "stopProgram", "setKeptPercent", "setSpare"]

/// One line of who came in and what was refused. `open` while the browser it let in is still in.
public struct LoginLine: Codable, Sendable, Equatable, Identifiable {
    public var id: Int64
    @Lenient public var at: Int64 = 0
    @Lenient public var personId: String = ""
    public var by: String?
    @Lenient public var kind: String = ""
    @Lenient public var device: String = ""
    @Lenient public var place: String = ""
    @Lenient public var times: Int = 0
    @Lenient public var open: Bool = false

    /// `person` is the name of another one, empty for the one who reads.
    public func title(_ person: String, _ pages: any PageWords) -> String {
        switch kind {
        case "entered": pages.record_entered(person)
        case "invited": pages.record_invited(person)
        case "wrongCode": pages.record_wrongCode(times)
        case "refused": pages.record_refused
        case "codeChanged": pages.record_codeChanged(person)
        case "role": pages.record_role(person)
        case "leaving": pages.record_leaving(person)
        case "staying": pages.record_staying(person)
        case "sentAway": pages.record_sentAway(person)
        // What a newer server records.
        default: kind
        }
    }

    public func detail(when: String, by name: String?, _ pages: any PageWords) -> String {
        [when, device, pages.record_place[place], name.map { pages.record_by($0) }]
            .compactMap { $0 }.filter { !$0.isEmpty }.joined(separator: ", ")
    }
}

/// The file of the record, a line with its two texts in quotes.
public func recordFile(_ lines: [(String, String)]) -> String {
    func quoted(_ cell: String) -> String { "\"\(cell.replacingOccurrences(of: "\"", with: "\"\""))\"" }
    return lines.map { "\(quoted($0.0)),\(quoted($0.1))" }.joined(separator: "\n")
}

/// How the bots work. Without `atOnce` it is what the computer can take, which `automatic` says.
public struct WorkPace: Codable, Sendable, Equatable {
    public var atOnce: Int?
    @Lenient public var planFirst: Bool = false
    @Lenient public var learns: Bool = false
    @Lenient public var outsideOnTouch: Bool = false
    /// The simplest requests are done without any bot.
    @Lenient public var shortcuts: Bool = false
    @Lenient public var automatic: Int = 0

    public init(atOnce: Int?, planFirst: Bool, learns: Bool, outsideOnTouch: Bool, shortcuts: Bool) {
        self.atOnce = atOnce
        self.planFirst = planFirst
        self.learns = learns
        self.outsideOnTouch = outsideOnTouch
        self.shortcuts = shortcuts
    }
}

/// How many may work at once, the one picked by talking among them.
public func paceCounts(_ atOnce: Int?) -> [Int] {
    Set([1, 2, 4, 8] + [atOnce].compactMap { $0 }).sorted()
}

public struct RunningProgram: Codable, Sendable, Equatable, Identifiable {
    public var pid: Int
    public var agentId: String?
    @Lenient public var seconds: Int = 0
    @Lenient public var command: String = ""

    public var id: Int { pid }
}

/// In the largest unit that says something of it.
public func lasting(_ seconds: Int) -> String {
    if seconds < 3600 { return "\(max(1, seconds / 60)) min" }
    return seconds < 86_400 ? "\(seconds / 3600) h" : "\(seconds / 86_400) d"
}

/// Who answers when the main account cannot.
public struct SpareModel: Codable, Sendable, Equatable {
    public var engine: String
    public var model: String

    public init(engine: String, model: String) {
        self.engine = engine
        self.model = model
    }
}

extension Command {
    private static func work(_ type: String, _ fields: [String: Value?] = [:]) -> Command {
        Command(type: type, fields: fields.compactMapValues { $0 })
    }

    public static func entries() -> Command { work("entries") }
    public static func disownEntry(_ id: Int64) -> Command { work("disownEntry", ["id": .number(id)]) }

    public static func setPace(_ pace: WorkPace) -> Command {
        work(
            "setPace",
            [
                "pace": .object([
                    "atOnce": pace.atOnce.map { .number(Int64($0)) } ?? .nothing,
                    "planFirst": .flag(pace.planFirst), "learns": .flag(pace.learns),
                    "outsideOnTouch": .flag(pace.outsideOnTouch), "shortcuts": .flag(pace.shortcuts),
                ])
            ])
    }

    public static func stopProgram(_ pid: Int) -> Command { work("stopProgram", ["pid": .number(Int64(pid))]) }

    public static func setKeptPercent(_ percent: Int) -> Command {
        work("setKeptPercent", ["percent": .number(Int64(percent))])
    }

    /// Without one, no account answers in its place.
    public static func setSpare(_ spare: SpareModel?, at: Int) -> Command {
        work(
            "setSpare",
            [
                "spare": spare.map { .object(["engine": .text($0.engine), "model": .text($0.model)]) },
                "at": spare == nil ? nil : .number(Int64(at)),
            ])
    }
}
