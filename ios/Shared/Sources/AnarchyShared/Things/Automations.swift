// What an automation is made of before the server has it, and what is said of it
// (web/src/automations/plan.ts and the blocks of the editor).

/// What each event may be asked to carry, the server's table, in the order they are offered. The first of
/// each is part of its sentence from the start.
public let eventFields: [(event: String, fields: [String])] = [
    ("mail_arrived", ["from", "subject", "account"]),
    ("file_arrived", ["type"]),
    ("item_made", ["kind", "list"]),
    ("item_done", ["kind", "list"]),
    ("item_due", ["kind", "list"]),
    ("item_late", ["kind", "list", "after"]),
    ("bot_done", ["bot"]),
    ("bot_failed", ["bot"]),
    ("bot_waits", ["bot", "after"]),
    ("quiet", ["after", "bot"]),
    ("event_soon", ["calendar", "before"]),
    ("event_changed", ["calendar"]),
    ("call", []),
    ("telegram", []),
    ("page_changed", ["watch"]),
    ("price_under", ["watch", "under"]),
    ("spent_over", ["over"]),
    ("meeting_ended", []),
    ("place", ["place", "moved"]),
    ("notice_arrived", ["app", "words"]),
]

/// Whether its not happening can be waited for.
public let missableEvents: Set<String> = [
    "mail_arrived", "file_arrived", "item_made", "item_done", "bot_done", "event_changed", "call", "telegram",
    "page_changed", "price_under", "meeting_ended", "place",
]

/// The ready ones, in the order of their words: what sets each off and the colour of its face.
public let automationExamples: [(event: String, color: String, filters: [String: String])] = [
    ("telegram", "pink", [:]),
    ("event_changed", "violet", [:]),
    ("item_made", "blue", ["kind": "bill"]),
]

/// A new one, of nobody, or a ready one taken by its place: the person says who does it.
public func newAutomation(_ id: String, ready: Int? = nil, _ pages: any PageWords) -> Automation {
    var made = Automation(id: id, event: "mail_arrived", steps: [PathStep(agentId: "")], ask: "outside", on: true)
    guard let at = ready, automationExamples.indices.contains(at) else { return made }
    let example = automationExamples[at]
    made.name = pages.automations_examples_name[at]
    made.event = example.event
    made.filters = example.filters
    let condition = pages.automations_examples_condition[at]
    if !condition.isEmpty { made.onlyIf = Condition(kind: "sentence", text: condition) }
    made.steps = [PathStep(agentId: "", task: pages.automations_examples_does[at])]
    return made
}

public func stepValues(_ steps: [PathStep]) -> Value {
    .list(
        steps.map { step in
            var one: [String: Value] = ["task": .text(step.task), "wait": .flag(step.wait)]
            if let bot = step.agentId { one["agentId"] = .text(bot) }
            if let title = step.title { one["title"] = .text(title) }
            if let ways = step.ways {
                one["ways"] = .list(
                    ways.map { way in
                        var to: [String: Value] = ["to": .number(Int64(way.to))]
                        if let condition = way.condition { to["if"] = .text(condition) }
                        return .object(to)
                    })
            }
            one["back"] = step.back.map { Value(of: $0) }
            one["deadline"] = step.deadline
            return .object(one)
        })
}

/// What of an automation the person decides, as it is sent: what is absent is not.
public func plan(of automation: Automation) -> Value {
    var sent: [String: Value] = [
        "id": .text(automation.id), "name": .text(automation.name), "event": .text(automation.event),
        "steps": stepValues(automation.steps), "ask": .text(automation.ask), "on": .flag(automation.on),
    ]
    if !automation.filters.isEmpty { sent["with"] = .object(automation.filters.mapValues(Value.text)) }
    if let condition = automation.onlyIf { sent["onlyIf"] = .object(condition.said) }
    if let missing = automation.missing {
        var by: [String: Value] = ["every": .text(missing.every), "day": .number(Int64(missing.day))]
        if let hour = missing.hour { by["hour"] = .number(Int64(hour)) }
        sent["missing"] = .object(by)
    }
    if let gather = automation.gather { sent["gather"] = .text(gather) }
    return .object(sent)
}

extension [Automation] {
    /// As they will be once what was written is done.
    public func after(_ writes: [Write]) -> [Automation] {
        writes.reduce(self) { list, write in
            let fields = write.command.fields
            switch write.command.type {
            case "removeAutomation":
                return list.filter { $0.id != fields["id"]?.string }
            case "setAutomation":
                return list.map { one in
                    var next = one
                    if next.id == fields["id"]?.string {
                        next.on = fields["on"] == .flag(true)
                        next.proposed = false
                    }
                    return next
                }
            case "putAutomation":
                guard var put = fields["automation"]?.read(Automation.self) else { return list }
                guard let at = list.firstIndex(where: { $0.id == put.id }) else { return list + [put] }
                // What the server counts stays as it was.
                put.times = list[at].times
                put.lastAt = list[at].lastAt
                put.off = list[at].off
                put.runs = list[at].runs
                var next = list
                next[at] = put
                return next
            default:
                return list
            }
        }
    }
}

/// The words before an event and the event itself.
public func eventSaid(_ pages: any PageWords, _ event: String) -> (lead: String, word: String) {
    switch event {
    case "mail_arrived": (pages.automations_events_mail_arrived_lead, pages.automations_events_mail_arrived_word)
    case "file_arrived": (pages.automations_events_file_arrived_lead, pages.automations_events_file_arrived_word)
    case "item_made": (pages.automations_events_item_made_lead, pages.automations_events_item_made_word)
    case "item_done": (pages.automations_events_item_done_lead, pages.automations_events_item_done_word)
    case "item_due": (pages.automations_events_item_due_lead, pages.automations_events_item_due_word)
    case "item_late": (pages.automations_events_item_late_lead, pages.automations_events_item_late_word)
    case "bot_done": (pages.automations_events_bot_done_lead, pages.automations_events_bot_done_word)
    case "bot_failed": (pages.automations_events_bot_failed_lead, pages.automations_events_bot_failed_word)
    case "bot_waits": (pages.automations_events_bot_waits_lead, pages.automations_events_bot_waits_word)
    case "quiet": (pages.automations_events_quiet_lead, pages.automations_events_quiet_word)
    case "event_soon": (pages.automations_events_event_soon_lead, pages.automations_events_event_soon_word)
    case "event_changed": (pages.automations_events_event_changed_lead, pages.automations_events_event_changed_word)
    case "call": (pages.automations_events_call_lead, pages.automations_events_call_word)
    case "telegram": (pages.automations_events_telegram_lead, pages.automations_events_telegram_word)
    case "page_changed": (pages.automations_events_page_changed_lead, pages.automations_events_page_changed_word)
    case "price_under": (pages.automations_events_price_under_lead, pages.automations_events_price_under_word)
    case "spent_over": (pages.automations_events_spent_over_lead, pages.automations_events_spent_over_word)
    case "meeting_ended": (pages.automations_events_meeting_ended_lead, pages.automations_events_meeting_ended_word)
    case "place": (pages.automations_events_place_lead, pages.automations_events_place_word)
    case "notice_arrived":
        (pages.automations_events_notice_arrived_lead, pages.automations_events_notice_arrived_word)
    default: ("", pages.automations_unknown(event))
    }
}

/// The same, of what did not happen.
public func missedSaid(_ pages: any PageWords, _ event: String) -> (lead: String, word: String) {
    switch event {
    case "mail_arrived": (pages.automations_missed_mail_arrived_lead, pages.automations_missed_mail_arrived_word)
    case "file_arrived": (pages.automations_missed_file_arrived_lead, pages.automations_missed_file_arrived_word)
    case "item_made": (pages.automations_missed_item_made_lead, pages.automations_missed_item_made_word)
    case "item_done": (pages.automations_missed_item_done_lead, pages.automations_missed_item_done_word)
    case "bot_done": (pages.automations_missed_bot_done_lead, pages.automations_missed_bot_done_word)
    case "event_changed": (pages.automations_missed_event_changed_lead, pages.automations_missed_event_changed_word)
    case "call": (pages.automations_missed_call_lead, pages.automations_missed_call_word)
    case "telegram": (pages.automations_missed_telegram_lead, pages.automations_missed_telegram_word)
    case "meeting_ended": (pages.automations_missed_meeting_ended_lead, pages.automations_missed_meeting_ended_word)
    case "page_changed": (pages.automations_missed_page_changed_lead, pages.automations_missed_page_changed_word)
    case "price_under": (pages.automations_missed_price_under_lead, pages.automations_missed_price_under_word)
    case "place": (pages.automations_missed_place_lead, pages.automations_missed_place_word)
    default: eventSaid(pages, event)
    }
}

/// The words of a field of an event: before it, its name and what stands for any.
public func fieldSaid(_ pages: any PageWords, _ field: String) -> (lead: String, name: String, any: String) {
    switch field {
    case "app":
        (pages.automations_fields_app_lead, pages.automations_fields_app_name, pages.automations_fields_app_any)
    case "words":
        (
            pages.automations_fields_words_lead, pages.automations_fields_words_name,
            pages.automations_fields_words_any
        )
    case "from":
        (pages.automations_fields_from_lead, pages.automations_fields_from_name, pages.automations_fields_from_any)
    case "subject":
        (
            pages.automations_fields_subject_lead, pages.automations_fields_subject_name,
            pages.automations_fields_subject_any
        )
    case "account":
        (
            pages.automations_fields_account_lead, pages.automations_fields_account_name,
            pages.automations_fields_account_any
        )
    case "type":
        (pages.automations_fields_type_lead, pages.automations_fields_type_name, pages.automations_fields_type_any)
    case "kind":
        (pages.automations_fields_kind_lead, pages.automations_fields_kind_name, pages.automations_fields_kind_any)
    case "list":
        (pages.automations_fields_list_lead, pages.automations_fields_list_name, pages.automations_fields_list_any)
    case "bot":
        (pages.automations_fields_bot_lead, pages.automations_fields_bot_name, pages.automations_fields_bot_any)
    case "calendar":
        (
            pages.automations_fields_calendar_lead, pages.automations_fields_calendar_name,
            pages.automations_fields_calendar_any
        )
    case "after":
        (pages.automations_fields_after_lead, pages.automations_fields_after_name, pages.automations_fields_after_any)
    case "watch":
        (pages.automations_fields_watch_lead, pages.automations_fields_watch_name, pages.automations_fields_watch_any)
    case "under":
        (pages.automations_fields_under_lead, pages.automations_fields_under_name, pages.automations_fields_under_any)
    case "over":
        (pages.automations_fields_over_lead, pages.automations_fields_over_name, pages.automations_fields_over_any)
    case "place":
        (pages.automations_fields_place_lead, pages.automations_fields_place_name, pages.automations_fields_place_any)
    case "moved":
        (pages.automations_fields_moved_lead, pages.automations_fields_moved_name, pages.automations_fields_moved_any)
    default:
        (
            pages.automations_fields_before_lead, pages.automations_fields_before_name,
            pages.automations_fields_before_any
        )
    }
}

public func runStateSaid(_ pages: any PageWords, _ state: String) -> String {
    switch state {
    case "pending": pages.automations_states_pending
    case "running": pages.automations_states_running
    case "waiting": pages.automations_states_waiting
    case "failed": pages.automations_states_failed
    case "stopped": pages.automations_states_stopped
    case "skipped": pages.automations_states_skipped
    default: pages.automations_states_done
    }
}

private func amountSaid(_ words: any Words, _ entry: RunEntry) -> String? {
    entry.amount.map { words.price(Amount(cents: $0.cents, currency: $0.currency)) }
}

/// What was done to a thing, as its kind says it.
func kindSaid(_ pages: any PageWords, _ kind: String, _ title: String) -> String {
    switch kind {
    case "noted": pages.deeds_kinds_noted(title)
    case "dropped": pages.deeds_kinds_dropped(title)
    case "changed": pages.deeds_kinds_changed(title)
    case "eventAdded": pages.deeds_kinds_eventAdded(title)
    case "eventChanged": pages.deeds_kinds_eventChanged(title)
    case "eventRemoved": pages.deeds_kinds_eventRemoved(title)
    case "sent": pages.deeds_kinds_sent(title)
    case "sorted": pages.deeds_kinds_sorted(title)
    case "left": pages.deeds_kinds_left(title)
    case "app": pages.deeds_kinds_app(title)
    case "site": pages.deeds_kinds_site(title)
    case "paid": pages.deeds_kinds_paid(title)
    case "adjusted": pages.deeds_kinds_adjusted(pages.adjust_names[title] ?? title)
    case "learned": pages.deeds_kinds_learned(title)
    case "helpEntered": pages.deeds_kinds_helpEntered()
    case "helpPace": pages.deeds_kinds_helpPace()
    case "helpDefaults": pages.deeds_kinds_helpDefaults()
    case "helpDefaultsUndone": pages.deeds_kinds_helpDefaultsUndone()
    default: title
    }
}

/// What a run did, as the list of all that bots did says it.
public func didSaid(_ words: any Words, _ pages: any PageWords, _ entry: RunEntry) -> String {
    let title = amountSaid(words, entry) ?? entry.title
    return kindSaid(pages, entry.kind, title)
}

/// What taking one thing back does.
public func backSaid(_ words: any Words, _ pages: any PageWords, _ entry: RunEntry) -> String {
    let things = [
        "task": pages.automations_things_task, "reminder": pages.automations_things_reminder,
        "entry": pages.automations_things_entry, "bill": pages.automations_things_bill,
        "expense": pages.automations_things_expense, "appointment": pages.automations_things_appointment,
        "document": pages.automations_things_document, "parcel": pages.automations_things_parcel,
        "medicine": pages.automations_things_medicine,
    ]
    var what = entry.title
    if entry.itemKind == "expense", let amount = amountSaid(words, entry) {
        what = pages.automations_spentOf(amount)
    } else if let thing = entry.itemKind.flatMap({ things[$0] }) {
        what = "\(thing) “\(entry.title)”"
    }
    let said =
        switch entry.kind {
        case "noted": pages.automations_goes_noted(what)
        case "dropped": pages.automations_goes_dropped(what)
        case "changed": pages.automations_goes_changed(what)
        case "eventAdded": pages.automations_goes_eventAdded(what)
        case "eventChanged": pages.automations_goes_eventChanged(what)
        case "eventRemoved": pages.automations_goes_eventRemoved(what)
        case "sorted": pages.automations_goes_sorted()
        case "adjusted": pages.automations_goes_adjusted(what)
        case "learned": pages.automations_goes_learned(what)
        default: what
        }
    return said.prefix(1).uppercased() + said.dropFirst()
}
