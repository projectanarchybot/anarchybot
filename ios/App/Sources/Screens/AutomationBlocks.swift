// The parts of the sentence of an automation (web/src/automations/WhenBlock.svelte, OnlyIfBlock.svelte,
// StepBlock.svelte and Block.svelte).
import AnarchyShared
import SwiftUI

private let defaultDay = 5
private let defaultHour = 18
private let monthDays = 31
private let weekDays = 7
private let dayHours = 24

/// What draws each event where it is chosen.
private let eventLooks: [String: (art: Art, tone: String)] = [
    "mail_arrived": (Icons.mail, "blue"), "file_arrived": (Icons.fileText, "violet"),
    "item_made": (Icons.squarePen, "green"), "item_done": (Icons.listChecks, "green"),
    "item_due": (Icons.alarmClock, "yellow"), "item_late": (Icons.clock, "pink"),
    "bot_done": (Icons.messageCircle, "green"), "bot_failed": (Icons.triangleAlert, "orange"),
    "bot_waits": (Icons.hand, "yellow"), "quiet": (Icons.messageCircle, "green"),
    "event_soon": (Icons.calendarClock, "violet"), "event_changed": (Icons.calendar, "violet"),
    "call": (Icons.plug, "blue"), "telegram": (Icons.send, "blue"), "page_changed": (Icons.globe, "blue"),
    "price_under": (Icons.shoppingBasket, "yellow"), "spent_over": (Icons.wallet, "green"),
    "meeting_ended": (Icons.messages, "violet"), "place": (Icons.mapPin, "orange"),
    "notice_arrived": (Icons.bell, "pink"),
]
private let ownDrawing: Set = [
    "page_changed", "price_under", "spent_over", "meeting_ended", "place", "notice_arrived",
]

/// The drawing of the block that says when: of the newer events, their own.
private func drawingOf(_ event: String) -> (art: Art, tone: String) {
    if ownDrawing.contains(event), let own = eventLooks[event] { return own }
    return (event == "mail_arrived" ? Icons.mail : Icons.zap, "orange")
}

/// One part of the sentence: its drawing, what it says and what may be done with it.
private struct Block<Drawing: View, Content: View>: View {
    @Environment(\.pages) var pages
    let label: String
    let ink: String
    var choices: [Choice] = []
    @ViewBuilder let drawing: Drawing
    @ViewBuilder let content: Content
    @State var menu = false

    var body: some View {
        Card {
            HStack(alignment: .top, spacing: 12) {
                drawing
                VStack(alignment: .leading, spacing: 8) {
                    Text(label).letters(Letters.s13, .semibold).foregroundStyle(inkOf(ink))
                    content
                }
                .frame(maxWidth: .infinity, alignment: .leading)
                if !choices.isEmpty {
                    IconButton(art: Icons.ellipsis, label: pages.automations_more(label), size: 44) { menu = true }
                }
            }
        }
        .sheet(isPresented: $menu) { ChoiceSheet(title: label, choices: choices) }
    }
}

private struct Drawn: View {
    let art: Art
    let color: String

    var body: some View {
        Icon(art: art, ink: tone(color), size: 48, lit: true)
    }
}

struct AutomationBlocks: View {
    @Environment(\.words) var words
    @Environment(\.pages) var pages
    let graph: Graph
    @Binding var draft: Automation
    /// What of the person's it can listen to.
    let own: Listed<Automation>

    var body: some View {
        when
        if draft.onlyIf != nil || draft.filters["subject"] != nil { onlyIf }
        if draft.gather != nil { gathered }
        ForEach(draft.steps.indices, id: \.self) { step($0) }
        Block(label: pages.automations_before, ink: "blue") {
            Drawn(art: Icons.hand, color: "blue")
        } content: {
            Text(pages.automations_ask).letters()
            Pick(
                name: pages.automations_ask,
                options: [
                    ("outside", pages.automations_asks_outside), ("always", pages.automations_asks_always),
                    ("never", pages.automations_asks_never),
                ],
                chosen: draft.ask
            ) { draft.ask = $0 }
        }
        if !graph.team.watches {
            PillButton(text: pages.automations_addStep, wide: true) { draft.steps.append(PathStep(agentId: "")) }
            if draft.onlyIf == nil && draft.missing == nil {
                PillButton(text: pages.automations_addCondition, wide: true) {
                    draft.onlyIf = Condition(kind: "sentence")
                }
            }
        }
    }

    /// The fields said in the sentence: the first of the event, and those that were given a value. The
    /// subject is said under "only if".
    private var shownFields: [String] {
        let fields = eventFields.first { $0.event == draft.event }?.fields ?? []
        return fields.enumerated()
            .filter { at, field in field != "subject" && (at == 0 || draft.filters[field] != nil) }
            .map(\.element)
    }

    private var whenChoices: [Choice] {
        let fields = eventFields.first { $0.event == draft.event }?.fields ?? []
        let shown = shownFields
        var found = fields.filter { !shown.contains($0) && draft.filters[$0] == nil }.map { field in
            Choice(name: pages.automations_addField(fieldSaid(pages, field).name)) { draft.filters[field] = "" }
        }
        found += shown.dropFirst().map { field in
            Choice(name: pages.automations_removeFilter(fieldSaid(pages, field).name)) { draft.filters[field] = nil }
        }
        if let missing = draft.missing {
            found.append(Choice(name: pages.automations_whenItHappens) { draft.missing = nil })
            let hour = pages.automations_atHour_name
            found.append(
                Choice(
                    name: missing.hour == nil
                        ? pages.automations_addField(hour) : pages.automations_removeFilter(hour)
                ) { draft.missing?.hour = missing.hour == nil ? defaultHour : nil })
        } else {
            // What did not happen is not gathered, and no bot can judge it.
            if missableEvents.contains(draft.event) {
                found.append(
                    Choice(name: pages.automations_ifMissing) {
                        draft.missing = Missing(every: "month", day: defaultDay)
                        draft.gather = nil
                        if draft.onlyIf?.kind == "sentence" { draft.onlyIf = nil }
                    })
            }
            if draft.gather == nil { found.append(Choice(name: pages.automations_gather) { draft.gather = "hour" }) }
        }
        return found
    }

    private func said(_ event: String) -> (lead: String, word: String) {
        draft.missing != nil ? missedSaid(pages, event) : eventSaid(pages, event)
    }

    private var when: some View {
        let drawing = drawingOf(draft.event)
        let shown = shownFields
        // The place waits to be offered: it is shown only where it was already chosen.
        let events = eventFields.map(\.event).filter {
            (draft.missing == nil || missableEvents.contains($0)) && ($0 != "place" || draft.event == "place")
        }
        return Block(label: pages.automations_when, ink: "orange", choices: whenChoices) {
            Drawn(art: drawing.art, color: drawing.tone)
        } content: {
            if !said(draft.event).lead.isEmpty { Text(said(draft.event).lead).letters() }
            if eventFields.contains(where: { $0.event == draft.event }) {
                Pick(
                    name: pages.automations_event, options: events.map { ($0, said($0).word) }, chosen: draft.event,
                    mark: { eventLooks[$0] }
                ) { event in
                    draft.event = event
                    draft.filters = [:]
                    if !missableEvents.contains(event) { draft.missing = nil }
                }
                .accessibilityIdentifier("automationEvent")
            } else {
                Text(said(draft.event).word).letters()
            }
            ForEach(shown, id: \.self) { field($0, first: $0 == shown.first) }
            if let missing = draft.missing { until(missing) }
            if draft.event == "call" { Note(pages.automations_address) }
        }
    }

    /// By when it has not happened: a day of the month or of the week, and the hour where one was chosen.
    @ViewBuilder
    private func until(_ missing: Missing) -> some View {
        Text(missing.every == "month" ? pages.automations_until_month : pages.automations_until_week).letters()
        Pick(
            name: pages.automations_untilWhen, options: untilDays, chosen: "\(missing.every):\(missing.day)"
        ) { chosen in
            let parts = chosen.split(separator: ":").map(String.init)
            draft.missing?.every = parts[0]
            draft.missing?.day = Int(parts[1]) ?? defaultDay
        }
        if let hour = missing.hour {
            Text(pages.automations_atHour_lead).letters()
            // As the phone writes hours, of 12 or of 24.
            Pick(
                name: pages.automations_atHour_name,
                options: (0..<dayHours).map { (String($0), hourSaid($0)) }, chosen: String(hour)
            ) { draft.missing?.hour = Int($0) }
        }
    }

    private var untilDays: [(value: String, text: String)] {
        let ofMonth: [(value: String, text: String)] = (1...monthDays).map {
            (value: "month:\($0)", text: pages.automations_monthDay(String($0)))
        }
        let ofWeek: [(value: String, text: String)] = (1...weekDays).map {
            (value: "week:\($0)", text: words.dayName($0).lowercased(with: words.locale))
        }
        return ofMonth + ofWeek
    }

    private func hourSaid(_ hour: Int) -> String {
        let at = Calendar.current.date(bySettingHour: hour, minute: 0, second: 0, of: Date()) ?? Date()
        return at.formatted(Date.FormatStyle(date: .omitted, time: .shortened).locale(words.locale))
    }

    /// What there is to choose a field from, when it is not written.
    private func offered(_ field: String) -> [(value: String, text: String)]? {
        switch field {
        case "type":
            return [
                ("image", pages.automations_fileTypes_image), ("text", pages.automations_fileTypes_text),
                ("other", pages.automations_fileTypes_other),
            ]
        case "kind":
            return [
                ("task", pages.automations_kinds_task), ("reminder", pages.automations_kinds_reminder),
                ("entry", pages.automations_kinds_entry), ("bill", pages.automations_kinds_bill),
                ("expense", pages.automations_kinds_expense), ("appointment", pages.automations_kinds_appointment),
                ("document", pages.automations_kinds_document), ("parcel", pages.automations_kinds_parcel),
                ("medicine", pages.automations_kinds_medicine),
            ]
        case "bot": return graph.team.bots.map { ($0.id, $0.name) }
        case "watch":
            let watched = draft.event == "price_under" ? "price" : "page"
            return own.watches.filter { $0.kind == watched }.map { ($0.id, $0.name) }
        case "place": return own.places.map { ($0.name, $0.name) }
        case "moved":
            return [("arrived", pages.automations_moved_arrived), ("left", pages.automations_moved_left)]
        default: return nil
        }
    }

    /// A field of the event: chosen from what there is, or written.
    @ViewBuilder
    private func field(_ name: String, first: Bool) -> some View {
        let said = fieldSaid(pages, name)
        let value = draft.filters[name] ?? ""
        if !said.lead.isEmpty { Text(said.lead).letters() }
        if let list = offered(name) {
            // The value it has is always among the choices.
            let kept = value.isEmpty || list.contains { $0.value == value } ? [] : [(value: value, text: value)]
            Pick(name: said.name, options: [(value: "", text: said.any)] + list + kept, chosen: value) {
                draft.filters[name] = $0.isEmpty ? nil : $0
            }
        } else {
            let counted = name == "after" || name == "before"
            PillField(
                hint: said.any.isEmpty ? said.name : said.any,
                text: Binding(
                    get: { draft.filters[name] ?? "" },
                    set: { draft.filters[name] = $0.isEmpty && first ? nil : $0 }),
                keyboard: counted ? .numberPad : name == "under" || name == "over" ? .decimalPad : .default)
            if counted {
                let hours = name == "after" && draft.event != "bot_waits" && draft.event != "quiet"
                Note(hours ? pages.automations_hours : pages.automations_minutes)
            }
        }
    }

    private var gathered: some View {
        Block(
            label: pages.automations_gathered, ink: "yellow",
            choices: [Choice(name: pages.automations_noGather) { draft.gather = nil }]
        ) {
            Drawn(art: Icons.inbox, color: "yellow")
        } content: {
            Text(pages.automations_gatherWait).letters()
            Pick(
                name: pages.automations_gatherWait,
                options: [
                    ("tenMinutes", pages.automations_gathers_tenMinutes), ("hour", pages.automations_gathers_hour),
                    ("day", pages.automations_gathers_day),
                ],
                chosen: draft.gather ?? "hour"
            ) { draft.gather = $0 }
            Text(pages.automations_once).letters()
        }
    }

    private var onlyIf: some View {
        var choices: [Choice] = []
        if draft.filters["subject"] != nil {
            choices.append(
                Choice(name: pages.automations_removeFilter(pages.automations_fields_subject_name)) {
                    draft.filters["subject"] = nil
                })
        }
        if draft.onlyIf != nil {
            choices.append(Choice(name: pages.automations_removeCondition) { draft.onlyIf = nil })
        }
        return Block(label: pages.automations_onlyIf, ink: "violet", choices: choices) {
            Drawn(art: Icons.funnel, color: "violet")
        } content: {
            if draft.filters["subject"] != nil {
                Text(pages.automations_fields_subject_lead).letters()
                PillField(
                    hint: pages.automations_fields_subject_any,
                    text: Binding(get: { draft.filters["subject"] ?? "" }, set: { draft.filters["subject"] = $0 }))
            }
            if let condition = draft.onlyIf { compared(condition) }
        }
    }

    private func part(_ path: WritableKeyPath<Condition, String>) -> Binding<String> {
        Binding(get: { draft.onlyIf?[keyPath: path] ?? "" }, set: { draft.onlyIf?[keyPath: path] = $0 })
    }

    @ViewBuilder
    private func compared(_ condition: Condition) -> some View {
        if condition.kind == "sentence" {
            Text(pages.automations_trueThat).letters()
            PillField(hint: pages.automations_conditionHint, text: part(\.text))
        } else {
            PillField(hint: pages.automations_field, text: part(\.field))
            Pick(
                name: pages.automations_condition,
                options: [
                    ("is", pages.automations_compare_is), ("has", pages.automations_compare_has),
                    ("over", pages.automations_compare_over), ("under", pages.automations_compare_under),
                ],
                chosen: condition.op
            ) { draft.onlyIf?.op = $0 }
            PillField(hint: pages.automations_value, text: part(\.value))
        }
    }

    private func step(_ at: Int) -> some View {
        let step = draft.steps[at]
        let waits = step.wait
        var choices = [
            Choice(name: waits ? pages.automations_noWait : pages.automations_wait) { draft.steps[at].wait = !waits }
        ]
        if at > 0 {
            choices.append(Choice(name: pages.automations_moveUp) { draft.steps.swapAt(at, at - 1) })
        }
        if draft.steps.count > 1 {
            choices.append(Choice(name: pages.automations_removeStep) { draft.steps.remove(at: at) })
        }
        // A step may be gone while what drew it is still on screen.
        let there = draft.steps.indices.contains(at)
        return Block(label: pages.automations_then, ink: "green", choices: choices) {
            if let id = step.agentId {
                let bot = graph.team.agent(id)
                BotFace(shape: bot.shape, tone: tone(bot.color), size: 48)
            } else {
                Drawn(art: Icons.hand, color: "green")
            }
        } content: {
            BotPick(
                team: graph.team, name: pages.automations_bot,
                chosen: Binding(
                    get: { there ? draft.steps[at].agentId ?? "" : "" }, set: { draft.steps[at].agentId = $0 }))
            PillField(
                hint: pages.automations_taskHint,
                text: Binding(get: { there ? draft.steps[at].task : "" }, set: { draft.steps[at].task = $0 }),
                lines: 2
            )
            .accessibilityIdentifier("stepTask")
            if waits { Note(pages.automations_afterAsking) }
        }
    }
}
