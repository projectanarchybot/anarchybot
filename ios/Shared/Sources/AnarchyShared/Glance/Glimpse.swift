// What a widget shows, with nothing of how it is drawn.

/// Where a touch leads: a place of the app, as an address of the web, or a deed without opening it.
public enum Tap: Sendable, Equatable {
    case open(String)
    case act(Act)
    /// A summary spoken by the server, only ever on a touch.
    case hear(String)
    /// A call to a bot, which only the button of a widget of the app may ask for: no address does.
    case call(String)
    /// The choices of the widget itself.
    case choose
}

public struct Face: Sendable, Equatable {
    public let shape: String
    public let color: String
    public let state: BotState

    public init(shape: String, color: String, state: BotState) {
        self.shape = shape
        self.color = color
        self.state = state
    }
}

public enum Glimpse: Sendable, Equatable {
    /// Only the mark or a drawing, and two lines: nothing to show, or something to do first.
    case note(Note)
    case ask(Ask)
    case one(One)
    case team(Team)
    case said(Said)
    case next(Next)
    case day(Day)
    case tasks(Tasks)
    case habit(Habit)
    case medicine(Medicine)
    case parcel(Parcel)
    case bill(Bill)
    case dinner(Dinner)
    case shopping(Shopping)
    case board(Board)
    case progress(Progress)
    case money(Money)
    case week(Week)

    public struct Press: Sendable, Equatable {
        public let label: String
        public let tap: Tap
        public var strong = false
        public var art: Art?
    }

    /// A square of a shortcut.
    public struct Jump: Sendable, Equatable {
        public let label: String
        public let art: Art
        public let color: String
        public let tap: Tap
    }

    public struct Mark: Sendable, Equatable {
        public let title: String
        public let done: Bool
        public var end = ""
        public var tap: Tap?
    }

    public struct Note: Sendable, Equatable {
        public let title: String
        public let note: String
        public let tap: Tap
        public var art: Art?
        public var color = "ink"

        /// Nothing to say yet, as while the system still loads a widget.
        public static let empty = Note(title: "anarchy", note: "", tap: .open("#/"))
    }

    public struct Ask: Sendable, Equatable {
        public let face: Face
        public let name: String
        public let line: String
        public let open: Tap
        /// The same conversation, already listening.
        public let talk: Tap
        public let shortcuts: [Jump]
    }

    public struct One: Sendable, Equatable {
        public let face: Face
        public let name: String
        public let line: String
        public let tone: String
        public let open: Tap
    }

    public struct Named: Sendable, Equatable {
        public let face: Face
        public let name: String
        public let open: Tap
    }

    public struct Team: Sendable, Equatable {
        public let bots: [Named]
        public let waiting: String
    }

    /// A bot, what it says in two lines and the buttons under it: a request, or the morning.
    public struct Said: Sendable, Equatable {
        public let face: Face
        public let title: String
        public let line: String
        public let open: Tap
        public let keys: [Press]
        /// A request stands out: its line and the edge of the card are orange.
        public var waits = false
        /// What the lock screen says of it: who waits and how many more, nothing of what is asked.
        public var locked: [String] = []
        /// How old what is shown is, when it is old.
        public var since: String?
    }

    public struct Next: Sendable, Equatable {
        public let art: Art
        public let time: String
        public let title: String
        public let place: String
        public let open: Tap
        /// All of it in the one line of the lock screen.
        public let line: String
    }

    public struct Hour: Sendable, Equatable {
        public let time: String
        public let art: Art
        public let color: String
        public let title: String
    }

    public struct Day: Sendable, Equatable {
        public let date: String
        public let title: String
        public let face: Face
        public let moments: [Hour]
        public let tasks: [Mark]
        public let talk: Press
        /// What a small widget shows of it: the next thing, or that there is none.
        public let next: Next?
        public let nothing: Note
        public let since: String?
    }

    public struct Tasks: Sendable, Equatable {
        public let title: String
        public let count: String
        public let tasks: [Mark]
        public let open: Tap
        public let since: String?
    }

    public struct Habit: Sendable, Equatable {
        public let done: Int
        public let of: Int
        public let count: String
        public let label: String
        public let plus: Tap?
        public let open: Tap
        public let since: String?
    }

    public struct Medicine: Sendable, Equatable {
        public let title: String
        public let time: String
        public let take: Press?
        public let open: Tap
        public let since: String?
    }

    public struct Parcel: Sendable, Equatable {
        public let headline: String
        public let line: String
        public let open: Tap
        public let since: String?
    }

    public struct Bill: Sendable, Equatable {
        public let title: String
        public let due: String
        public let amount: String
        public let keys: [Press]
        public let open: Tap
        public let since: String?
    }

    public struct Dinner: Sendable, Equatable {
        public let label: String
        public let title: String
        public let missing: String
        public let add: Press?
        public let open: Tap
        public let since: String?
    }

    public struct Shopping: Sendable, Equatable {
        public let title: String
        public let line: String
        public let count: String
        public let rows: [Mark]
        public let more: Press
        public let open: Tap
        public let since: String?
    }

    public struct Tally: Sendable, Equatable {
        public let number: Int
        public let label: String
        public let marked: Bool
    }

    public struct Card: Sendable, Equatable {
        public let face: Face
        public let title: String
        public let line: String
        public let tone: String
        public let open: Tap
    }

    public struct Board: Sendable, Equatable {
        public let title: String
        public let counts: [Tally]
        public let cards: [Card]
        public let open: Tap
        public let since: String?
    }

    /// A step of a flow: a bot's, or the person's when there is no face.
    public struct Stage: Sendable, Equatable {
        public let face: Face?
        public let label: String
    }

    public struct Progress: Sendable, Equatable {
        public let title: String
        public let count: String
        public let stages: [Stage]
        public let open: Tap
    }

    public struct Money: Sendable, Equatable {
        public let title: String
        public let amount: String
        public let note: String
        /// Over the ceiling: said by the words, and by their colour.
        public let over: Bool
        /// Nothing without a ceiling, and so no bar.
        public let part: Double?
        public let open: Tap
        public let since: String?
    }

    /// A number of the week and how far it got.
    public struct Measure: Sendable, Equatable {
        public let label: String
        public let value: String
        public let part: Double
        public let color: String
    }

    public struct Week: Sendable, Equatable {
        public let title: String
        public let line: String
        public let numbers: [Measure]
        public let open: Tap
        public let since: String?
    }
}
