// Any piece of the JSON of the wire, for what the app only passes on or looks a few names up in.
import Foundation

public enum Value: Codable, Sendable, Equatable {
    case nothing
    case flag(Bool)
    case number(Int64)
    case decimal(Double)
    case text(String)
    case list([Value])
    case object([String: Value])

    public init(from decoder: any Decoder) throws {
        let container = try decoder.singleValueContainer()
        if container.decodeNil() {
            self = .nothing
        } else if let flag = try? container.decode(Bool.self) {
            self = .flag(flag)
        } else if let number = try? container.decode(Int64.self) {
            self = .number(number)
        } else if let decimal = try? container.decode(Double.self) {
            self = .decimal(decimal)
        } else if let text = try? container.decode(String.self) {
            self = .text(text)
        } else if let list = try? container.decode([Value].self) {
            self = .list(list)
        } else {
            self = .object(try container.decode([String: Value].self))
        }
    }

    public func encode(to encoder: any Encoder) throws {
        var container = encoder.singleValueContainer()
        switch self {
        case .nothing: try container.encodeNil()
        case .flag(let flag): try container.encode(flag)
        case .number(let number): try container.encode(number)
        case .decimal(let decimal): try container.encode(decimal)
        case .text(let text): try container.encode(text)
        case .list(let list): try container.encode(list)
        case .object(let object): try container.encode(object)
        }
    }

    public var string: String? {
        if case .text(let text) = self { text } else { nil }
    }

    public var int: Int? {
        if case .number(let number) = self { Int(number) } else { nil }
    }

    public var isYes: Bool {
        if case .flag(true) = self { true } else { false }
    }

    public var items: [Value] {
        if case .list(let list) = self { list } else { [] }
    }

    public var fields: [String: Value] {
        if case .object(let object) = self { object } else { [:] }
    }

    public subscript(name: String) -> Value? {
        if case .object(let object) = self { object[name] } else { nil }
    }
}

extension Value: Absent {
    public static var absent: Value { .object([:]) }
}

extension Value: ExpressibleByStringLiteral, ExpressibleByBooleanLiteral {
    public init(stringLiteral value: String) {
        self = .text(value)
    }

    public init(booleanLiteral value: Bool) {
        self = .flag(value)
    }
}

extension Value {
    /// What something written as JSON is, for what is sent back and what is put over what was read.
    public init(of one: some Encodable) {
        let data = (try? JSONEncoder().encode(one)) ?? Data()
        self = (try? JSONDecoder().decode(Value.self, from: data)) ?? .nothing
    }

    public func read<Read: Decodable>(_: Read.Type) -> Read? {
        guard let data = try? JSONEncoder().encode(self) else { return nil }
        return try? JSONDecoder().decode(Read.self, from: data)
    }
}
