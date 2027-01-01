// The flows, as far as the pages read them (crates/server: flows).

/// A way from a step to a later one, by its position, taken when `condition` holds.
public struct PathWay: Codable, Sendable, Equatable {
    public var to: Int
    public var condition: String?

    enum CodingKeys: String, CodingKey {
        case to
        case condition = "if"
    }

    public init(to: Int, condition: String? = nil) {
        self.to = to
        self.condition = condition
    }
}

/// A step of an automation or of a flow. In a flow one without a bot is of the person, and one still
/// to be chosen has an empty one. Without `ways`, on to the step after it.
public struct PathStep: Codable, Sendable, Equatable {
    public var agentId: String?
    @Lenient public var task: String = ""
    /// The person is asked before it begins.
    @Lenient public var wait: Bool = false
    public var title: String?
    public var ways: [PathWay]?

    public init(agentId: String?, task: String = "", title: String? = nil, ways: [PathWay]? = nil) {
        self.agentId = agentId
        self.task = task
        self.title = title
        self.ways = ways
    }
}

public struct SavedFlow: Codable, Sendable, Equatable, Identifiable {
    public var id: String
    @Lenient public var name: String = ""
    @Lenient public var steps: [PathStep] = []
    /// A bot proposed it: it does not run until the person accepts it.
    @Lenient public var proposed: Bool = false

    public init(id: String, name: String = "", steps: [PathStep] = []) {
        self.id = id
        self.name = name
        self.steps = steps
    }
}
