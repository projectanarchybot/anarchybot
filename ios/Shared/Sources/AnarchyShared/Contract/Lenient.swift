// What the server leaves out is taken as nothing, so that the app does not fall on an older or a newer one.

/// What a field holds when it is not there.
public protocol Absent: Codable, Equatable {
    static var absent: Self { get }
}

extension String: Absent {
    public static var absent: String { "" }
}

extension Bool: Absent {
    public static var absent: Bool { false }
}

extension Int: Absent {
    public static var absent: Int { 0 }
}

extension Double: Absent {
    public static var absent: Double { 0 }
}

extension Int64: Absent {
    public static var absent: Int64 { 0 }
}

extension Array: Absent where Element: Codable & Equatable {
    public static var absent: [Element] { [] }
}

extension Dictionary: Absent where Key: Codable, Value: Codable & Equatable {
    public static var absent: [Key: Value] { [:] }
}

@propertyWrapper
public struct Lenient<Value: Absent & Sendable>: Codable, Sendable, Equatable {
    public var wrappedValue: Value

    public init(wrappedValue: Value) {
        self.wrappedValue = wrappedValue
    }

    public init(from decoder: any Decoder) throws {
        let container = try decoder.singleValueContainer()
        wrappedValue = container.decodeNil() ? Value.absent : try container.decode(Value.self)
    }

    public func encode(to encoder: any Encoder) throws {
        var container = encoder.singleValueContainer()
        try container.encode(wrappedValue)
    }
}

extension Lenient: Hashable where Value: Hashable {}

extension KeyedDecodingContainer {
    public func decode<Value: Sendable>(_: Lenient<Value>.Type, forKey key: Key) throws -> Lenient<Value> {
        try decodeIfPresent(Lenient<Value>.self, forKey: key) ?? Lenient(wrappedValue: Value.absent)
    }
}
