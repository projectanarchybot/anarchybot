// What the pages of money and of lists read of the server, apart from the things themselves.

/// How many of each kind, and of each list of the person, there are and still wait.
public struct KindCount: Codable, Sendable, Equatable {
    public var kind: String
    @Lenient public var list: String = ""
    @Lenient public var open: Int = 0
    @Lenient public var total: Int = 0
    @Lenient public var everybody: Bool = false
}

/// One change of a list, told by what it did. Only the latest of a thing can be undone.
public struct ListChange: Codable, Sendable, Equatable {
    public var id: String
    @Lenient public var title: String = ""
    /// `added`, `done`, `undone`, `removed` or `changed`.
    @Lenient public var what: String = ""
    @Lenient public var at: Int64 = 0
    @Lenient public var by: String = ""
    @Lenient public var latest: Bool = false
}

/// What a month spent in one currency, in cents, as every amount here.
public struct MoneyMonth: Codable, Sendable, Equatable {
    public var currency: String
    @Lenient public var total: Int64 = 0
    @Lenient public var before: Int64 = 0
    /// `[category, amount]`, the largest first; `""` is the ones without.
    @Lenient public var categories: [[Value]] = []
}

public struct Subscriptions: Codable, Sendable, Equatable {
    public var currency: String
    @Lenient public var monthly: Int64 = 0
}

public struct MoneyOfMonth: Codable, Sendable, Equatable {
    @Lenient public var months: [MoneyMonth] = []
    @Lenient public var last: [Item] = []
    @Lenient public var subscriptions: [Subscriptions] = []
}
