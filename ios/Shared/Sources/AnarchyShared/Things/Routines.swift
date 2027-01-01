// What a routine is made of before the server has it: the ready ones, a new one and what of one is sent
// (web/src/routines/examples.ts, plan.ts and rules.ts), as on Android (Routines.kt).
import Foundation

private let everyDay = [1, 2, 3, 4, 5, 6, 7]
private let workdays = [1, 2, 3, 4, 5]
private let watchEvery = 360

private func clockAt(_ at: String, _ days: [Int] = everyDay) -> When {
    When(kind: "clock", days: days, at: at)
}

/// `color` is of the face on its card.
public struct RoutineExample: Sendable, Equatable, Identifiable {
    public var key: String
    public var color: String
    public var when: When
    var watches: String?

    public var id: String { key }
}

public let routineExamples: [RoutineExample] = [
    RoutineExample(key: "morning", color: "violet", when: clockAt("07:00")),
    RoutineExample(key: "month", color: "blue", when: When(kind: "clock", at: "18:00", monthDay: 31)),
    RoutineExample(key: "menu", color: "pink", when: clockAt("18:00", [7])),
    RoutineExample(key: "mail", color: "green", when: clockAt("08:00", workdays)),
    RoutineExample(key: "bills", color: "blue", when: clockAt("12:00")),
    RoutineExample(key: "night", color: "orange", when: clockAt("21:00")),
    RoutineExample(key: "week", color: "orange", when: clockAt("18:00", [7])),
    RoutineExample(key: "meetings", color: "orange", when: clockAt("07:30", workdays)),
    RoutineExample(key: "news", color: "yellow", when: clockAt("08:00"), watches: "news"),
    RoutineExample(key: "study", color: "violet", when: clockAt("19:00", workdays)),
    RoutineExample(key: "words", color: "yellow", when: clockAt("09:00")),
]

/// The name and the task of a ready one.
public func exampleWords(_ pages: any PageWords, _ key: String) -> (name: String, task: String) {
    switch key {
    case "morning": (pages.routinesPage_examples_morning_name, pages.routinesPage_examples_morning_task)
    case "month": (pages.routinesPage_examples_month_name, pages.routinesPage_examples_month_task)
    case "menu": (pages.routinesPage_examples_menu_name, pages.routinesPage_examples_menu_task)
    case "mail": (pages.routinesPage_examples_mail_name, pages.routinesPage_examples_mail_task)
    case "bills": (pages.routinesPage_examples_bills_name, pages.routinesPage_examples_bills_task)
    case "night": (pages.routinesPage_examples_night_name, pages.routinesPage_examples_night_task)
    case "week": (pages.routinesPage_examples_week_name, pages.routinesPage_examples_week_task)
    case "meetings": (pages.routinesPage_examples_meetings_name, pages.routinesPage_examples_meetings_task)
    case "news": (pages.routinesPage_examples_news_name, pages.routinesPage_examples_news_task)
    case "study": (pages.routinesPage_examples_study_name, pages.routinesPage_examples_study_task)
    default: (pages.routinesPage_examples_words_name, pages.routinesPage_examples_words_task)
    }
}

/// Where each kind of rule begins, as the form offers it.
public func startOf(_ kind: String) -> When {
    switch kind {
    case "every": When(kind: "every", minutes: 240)
    case "call": When(kind: "call")
    default: clockAt("09:00", workdays)
    }
}

/// A new one, of nobody: the person says who does it.
public func newRoutine(_ id: String, zone: String) -> Routine {
    Routine(id: id, on: true, when: startOf("clock"), zone: zone, where: "same")
}

/// A new watch of a price, to be given its page.
public func newWatch(_ id: String, zone: String) -> Routine {
    var routine = newRoutine(id, zone: zone)
    routine.when = When(kind: "every", minutes: watchEvery)
    routine.onlyNews = true
    routine.check = Check(when: "page_changed")
    routine.watch = Watch(kind: "price")
    return routine
}

/// A ready one taken by its key, or nothing for a key there is none of.
public func readyRoutine(_ key: String, _ id: String, zone: String, _ pages: any PageWords) -> Routine? {
    guard let example = routineExamples.first(where: { $0.key == key }) else { return nil }
    let said = exampleWords(pages, key)
    var routine = newRoutine(id, zone: zone)
    routine.name = said.name
    routine.task = said.task
    routine.when = example.when
    // What a watch brings is only told when there is something new.
    if let watches = example.watches {
        routine.watch = Watch(kind: watches, detail: pages.routinesPage_examples_news_detail)
        routine.onlyNews = true
    }
    return routine
}

/// What can be checked before a routine runs, by the field each one asks.
public let watched = [
    "item_done": "task", "conversation_ended": "conversation", "file_exists": "file", "file_changed": "file",
    "page_answers": "page", "page_changed": "page",
]

private func whenSent(_ at: When) -> Value {
    var sent: [String: Value] = ["kind": .text(at.kind)]
    let days = Value.list(at.days.map { .number(Int64($0)) })
    switch at.kind {
    case "every":
        sent["minutes"] = .number(Int64(at.minutes))
        sent["from"] = at.from.map(Value.text)
        sent["to"] = at.to.map(Value.text)
        if !at.days.isEmpty { sent["days"] = days }
    case "clock":
        sent["days"] = days
        sent["at"] = .text(at.at)
        if !at.also.isEmpty { sent["also"] = .list(at.also.map(Value.text)) }
        sent["monthDay"] = at.monthDay.map { .number(Int64($0)) }
        sent["month"] = at.month.map { .number(Int64($0)) }
    case "call": break
    // Of a newer server: as it came.
    default: return .object(at.said)
    }
    return .object(sent)
}

/// What of a routine the person decides, as it is sent: what is absent is not.
public func planOf(_ routine: Routine) -> Value {
    var sent: [String: Value] = [
        "id": .text(routine.id), "name": .text(routine.name), "agentId": .text(routine.agentId),
        "task": .text(routine.task), "on": .flag(routine.on), "when": whenSent(routine.when),
        "zone": .text(routine.zone), "where": .text(routine.where),
    ]
    sent["flowId"] = routine.flowId.map(Value.text)
    sent["until"] = routine.until.map(Value.text)
    if routine.onlyNews { sent["onlyNews"] = true }
    if routine.ring { sent["ring"] = true }
    if !routine.also.isEmpty { sent["also"] = .list(routine.also.map(Value.text)) }
    sent["missed"] = routine.missed.map(Value.text)
    if routine.remember { sent["remember"] = true }
    sent["perDay"] = routine.perDay.map { .number(Int64($0)) }
    sent["overlap"] = routine.overlap.map(Value.text)
    sent["model"] = routine.model
    sent["maxMinutes"] = routine.maxMinutes.map { .number(Int64($0)) }
    // Only what there is of each, as the server reads it.
    sent["check"] = routine.check.map { Value(of: $0) }
    sent["watch"] = routine.watch.map { Value(of: $0) }
    return .object(sent)
}

extension [Routine] {
    /// The routines with what the person changed, and still waits to be sent, already in them.
    public func after(_ writes: [Write]) -> [Routine] {
        writes.reduce(self) { list, write in
            switch write.command.type {
            case "removeRoutine": return list.filter { $0.id != write.command.fields["id"]?.string }
            case "putRoutine":
                guard var put = write.command.fields["routine"]?.read(Routine.self) else { return list }
                guard let at = list.firstIndex(where: { $0.id == put.id }) else { return list + [put] }
                // What only the server knows stays as it was until it says otherwise.
                (put.next, put.off, put.state, put.runs) = (list[at].next, list[at].off, list[at].state, list[at].runs)
                var changed = list
                changed[at] = put
                return changed
            default: return list
            }
        }
    }
}
