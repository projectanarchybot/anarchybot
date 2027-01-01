// What the pages opened from the apps ask of the server, apart from what every screen asks (Commands.swift).

/// Every command of these pages.
let pageCommandsSent = [
    "items", "saveItem", "moveItem", "startItem", "finishItem", "removeItem", "boardLine", "lineUp", "agenda",
    "calendars", "addCalendar", "removeCalendar", "refreshCalendars", "putEvent", "money", "routines",
    "putRoutine", "runRoutine", "removeRoutine", "newCallAddress", "waits", "cancelWait", "writeFrom", "flows",
]

/// A command with what is given, leaving out what is not there.
private func plain(_ type: String, _ fields: [String: Value?] = [:]) -> Command {
    Command(type: type, fields: fields.compactMapValues { $0 })
}

private func texts(_ values: [String]) -> Value {
    .list(values.map(Value.text))
}

extension Command {
    static func items(
        page: Int, stage: String? = nil, from: String? = nil, to: String? = nil, done: Bool? = nil,
        doneSince: Int64? = nil, kind: String? = nil
    ) -> Command {
        plain(
            "items",
            [
                "stage": stage.map(Value.text), "from": from.map(Value.text), "to": to.map(Value.text),
                "done": done.map(Value.flag), "doneSince": doneSince.map(Value.number), "kind": kind.map(Value.text),
                "page": .number(Int64(page)),
            ])
    }

    /// `item` has what changes of it, and the version it was read at, 0 for a new one.
    public static func saveItem(_ item: [String: Value]) -> Command {
        plain("saveItem", ["item": .object(item)])
    }

    public static func moveItem(_ id: String, to stage: String, before: String? = nil) -> Command {
        plain("moveItem", ["id": .text(id), "stage": .text(stage), "before": before.map(Value.text)])
    }

    public static func startItem(_ id: String) -> Command {
        plain("startItem", ["id": .text(id)])
    }

    /// Which dose of a medicine, `HH:MM`, when it is one.
    public static func finishItem(_ id: String, done: Bool, at: String? = nil) -> Command {
        plain("finishItem", ["id": .text(id), "done": .flag(done), "at": at.map(Value.text)])
    }

    public static func removeItem(_ id: String) -> Command {
        plain("removeItem", ["id": .text(id)])
    }

    /// What a month spent, `YYYY-MM`.
    public static func money(month: String) -> Command {
        plain("money", ["month": .text(month)])
    }

    public static func routines() -> Command {
        plain("routines")
    }

    /// `routine` is what `planOf` gives.
    public static func putRoutine(_ routine: Value) -> Command {
        plain("putRoutine", ["routine": routine])
    }

    public static func runRoutine(_ id: String) -> Command {
        plain("runRoutine", ["id": .text(id)])
    }

    public static func removeRoutine(_ id: String) -> Command {
        plain("removeRoutine", ["id": .text(id)])
    }

    /// A new address to call a routine at, told once.
    static func newCallAddress(_ id: String) -> Command {
        plain("newCallAddress", ["id": .text(id)])
    }

    static func waits() -> Command {
        plain("waits")
    }

    public static func cancelWait(_ id: String) -> Command {
        plain("cancelWait", ["id": .text(id)])
    }

    /// `what` is `routine` or `automation`: a sentence that fills the form, and changes nothing.
    static func writeFrom(_ what: String, _ sentence: String) -> Command {
        plain("writeFrom", ["what": .text(what), "sentence": .text(sentence)])
    }

    static func flows() -> Command {
        plain("flows")
    }

    static func boardLine() -> Command {
        plain("boardLine")
    }

    public static func lineUp(_ projectId: String, _ ids: [String]) -> Command {
        plain("lineUp", ["projectId": .text(projectId), "ids": texts(ids)])
    }

    static func agenda(from: String, to: String) -> Command {
        plain("agenda", ["from": .text(from), "to": .text(to)])
    }

    static func calendars() -> Command {
        plain("calendars")
    }

    public static func addCalendar(_ calendar: [String: Value]) -> Command {
        plain("addCalendar", ["calendar": .object(calendar)])
    }

    public static func removeCalendar(_ id: String) -> Command {
        plain("removeCalendar", ["id": .text(id)])
    }

    public static func refreshCalendars() -> Command {
        plain("refreshCalendars")
    }

    public static func putEvent(_ event: [String: Value]) -> Command {
        plain("putEvent", ["event": .object(event)])
    }

    /// Takes an event out of its calendar.
    public static func takeOut(_ eventId: String) -> Command {
        putEvent(["id": .text(eventId), "remove": .flag(true)])
    }
}
