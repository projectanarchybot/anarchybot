// The shapes of what the web draws and writes, which the files made from it are filled with.

/// A size of letter and the height of its line.
public struct LetterSize: Sendable, Equatable {
    public var font: Double
    public var line: Double

    public init(_ font: Double, _ line: Double) {
        self.font = font
        self.line = line
    }
}

/// An icon: its parts and body, with the piece and the mark that take colours of their own when it is
/// lit, or a sign drawn as a line.
public struct Art: Sendable, Equatable {
    public var parts = ""
    public var body = ""
    public var piece = ""
    public var mark = ""
    public var sign: String?

    public init(parts: String, body: String, piece: String, mark: String) {
        self.parts = parts
        self.body = body
        self.piece = piece
        self.mark = mark
    }

    public init(sign: String) {
        self.sign = sign
    }
}

/// The eyes of a bot in one state. Without a width they are filled; with `least`, never too fine to see.
public struct Eyes: Sendable {
    public var path: String
    public var color: UInt32
    public var width: Double
    public var least: Bool

    public init(path: String, color: UInt32, width: Double, least: Bool) {
        self.path = path
        self.color = color
        self.width = width
        self.least = least
    }
}

/// One circle of the mark: filled with a named colour, or a ring of ink.
public struct MarkDot: Sendable {
    public var x: Double
    public var y: Double
    public var radius: Double
    public var stroke: Double
    public var color: String

    public init(x: Double, y: Double, radius: Double, stroke: Double, color: String) {
        self.x = x
        self.y = y
        self.radius = radius
        self.stroke = stroke
        self.color = color
    }
}

/// The icon and the named colour an app goes by, and the part of the list of apps it is shown in.
public struct AppLook: Sendable {
    public var icon: Art
    public var color: String
    public var group: String
    /// In the menu before the person chooses anything.
    public var starts: Bool
    /// Only there with everything shown.
    public var advanced: Bool

    public init(icon: Art, color: String, group: String, starts: Bool, advanced: Bool) {
        self.icon = icon
        self.color = color
        self.group = group
        self.starts = starts
        self.advanced = advanced
    }
}

/// How a skill of the store is drawn: its icon, and the name and colour the server keeps of it.
public struct SkillLook: Sendable {
    public var icon: Art
    public var tone: String
    public var mark: String

    public init(icon: Art, tone: String, mark: String) {
        self.icon = icon
        self.tone = tone
        self.mark = mark
    }
}

/// Words looked up by a name, in the order the web lists them, which choices are shown in.
public struct WordTable<Value: Sendable>: Sendable, ExpressibleByDictionaryLiteral {
    public let pairs: [(key: String, value: Value)]

    public init(dictionaryLiteral elements: (String, Value)...) {
        pairs = elements.map { (key: $0.0, value: $0.1) }
    }

    public subscript(key: String) -> Value? {
        pairs.first { $0.key == key }?.value
    }
}

/// One thing the form of a kind asks.
public struct FormField: Sendable, Equatable {
    public var name: String
    public var type: String
}

/// What draws a kind of thing and what its form asks.
public struct KindLook: Sendable, Equatable {
    public var icon: Art
    public var tone: String
    public var fields: [FormField]
    /// `when` or `due`, where it has a day.
    public var day: String?
    public var insists: Bool
    public var rings: Bool
}

public struct CategoryLook: Sendable, Equatable {
    public var key: String
    public var icon: Art
    public var tone: String
}
