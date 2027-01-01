// The form of a thing, the one of every kind: what it asks comes from the table of the web
// (web/src/things/ItemForm.svelte).
import AnarchyShared
import SwiftUI

/// What a new thing begins with.
struct Begun {
    var title = ""
    var data: [String: Value] = [:]
    var day = ""
    var list = ""
    var everybody: Bool?
}

/// What the person has open in the form: a new thing of these kinds, or one that is there.
struct Writing: Identifiable {
    let id = newId()
    let kinds: [String]
    var item: Item?
    var start = Begun()
}

private func textOf(_ value: Value?) -> String {
    switch value {
    case .list(let list)?: list.map { textOf($0) }.joined(separator: ", ")
    case .text(let text)?: text
    case .number(let number)?: String(number)
    case .decimal(let decimal)?: written(decimal)
    case .flag(let flag)?: String(flag)
    default: ""
    }
}

struct ThingForm: View {
    @Environment(\.words) private var words
    @Environment(\.pages) private var pages
    @Environment(\.dismiss) private var dismiss
    let graph: Graph
    /// What the dialog opened with, not what arrives while it is filled in.
    private let opened: Item?
    private let kinds: [String]
    private let start: Begun
    @State private var kind: String
    @State private var title: String
    @State private var day: String
    @State private var insist: Bool
    @State private var ring: Bool
    @State private var values: [String: String]
    @State private var times: [String]
    @State private var another = ""
    @State private var removing = false

    init(graph: Graph, writing: Writing) {
        self.graph = graph
        let item = writing.item
        opened = item
        kinds = writing.kinds
        start = writing.start
        _kind = State(initialValue: item?.kind ?? writing.kinds.first ?? "")
        _title = State(initialValue: item?.title ?? writing.start.title)
        // Today whatever the kind: the one chosen afterwards may be one that has a day.
        let begins = writing.start.day.isEmpty ? Days.text(Date()) : writing.start.day
        _day = State(initialValue: item?.day ?? begins)
        _insist = State(initialValue: item?.insist ?? false)
        _ring = State(initialValue: item?.ring != nil)
        let data = item?.data.fields ?? writing.start.data
        var values = data.mapValues { textOf($0) }
        if let cents = data["amount"]?["cents"], case .number(let number) = cents {
            values["amount"] = typedAmount(number, language: graph.words.language)
        }
        _values = State(initialValue: values)
        _times = State(initialValue: data["times"]?.items.compactMap(\.string) ?? [])
    }

    private var look: KindLook? { thingKinds[kind] }

    var body: some View {
        let adding = opened == nil
        SheetBox(title: (adding ? pages.things_kinds_add[kind] : pages.things_kinds_change[kind]) ?? "") {
            if adding && kinds.count > 1 {
                Segmented(
                    name: pages.things_which,
                    options: kinds.map { ($0, pages.things_kinds_name[$0] ?? $0) }, chosen: kind
                ) { kind = $0 }
            }
            let heading = pages.things_kinds_title[kind] ?? ""
            FieldLabel(heading)
            PillField(hint: heading, text: $title)
                .accessibilityIdentifier("thingName")
                .onChange(of: title) { _, value in
                    if value.count > titleMost { title = String(value.prefix(titleMost)) }
                }
            ForEach(look?.fields ?? [], id: \.name) { field($0) }
            if let dayKind = look?.day {
                let label = dayKind == "due" ? pages.things_due : pages.things_when
                DayField(label: label, value: $day)
            }
            if look?.insists == true {
                SwitchLine(label: pages.things_insist, on: $insist)
                Note(pages.things_insistHelp)
            }
            if look?.rings == true && graph.team.workspace?.calls == true {
                SwitchLine(label: pages.things_ringMe, on: $ring)
                Note(pages.things_ringMeHelp)
            }
            if let opened {
                Flow {
                    PillButton(text: words.remove, fill: .quiet) { removing = true }
                    if kind == "bill" && opened.doneAt == nil {
                        PillButton(text: pages.things_markPaid, fill: .quiet) {
                            let command = Command.finishItem(opened.id, done: true)
                            graph.tell { $0.write(command) }
                            dismiss()
                        }
                    }
                }
            }
        } foot: {
            Submit(text: pages.things_keep, action: save)
                .disabled(title.trimmingCharacters(in: .whitespaces).isEmpty)
                .accessibilityIdentifier("saveThing")
        }
        .sheet(isPresented: $removing) {
            if let opened {
                Confirm(
                    title: words.form_removeTitle(opened.title), text: pages.things_removeText,
                    confirm: words.form_removeConfirm(opened.title)
                ) {
                    let command = Command.removeItem(opened.id)
                    graph.tell { $0.write(command) }
                    dismiss()
                }
            }
        }
    }

    private func typed(_ name: String) -> Binding<String> {
        Binding(get: { values[name] ?? "" }, set: { values[name] = $0 })
    }

    @ViewBuilder
    private func field(_ field: FormField) -> some View {
        let label = pages.things_fields[field.name] ?? pages.things_kinds_name[kind] ?? ""
        switch field.type {
        case "times":
            FieldLabel(label)
            Flow {
                ForEach(times, id: \.self) { time in
                    PillButton(text: clockSaid(time), height: 44) { times.removeAll { $0 == time } }
                        .accessibilityLabel(pages.things_dropTime(clockSaid(time)))
                }
            }
            DayField(label: pages.things_addTime, value: $another, hour: true)
            if !another.isEmpty {
                PillButton(text: pages.things_addTime, height: 44) {
                    if !times.contains(another) { times = (times + [another]).sorted() }
                    another = ""
                }
                .accessibilityIdentifier("addTime")
            }
        case "every":
            Segmented(
                name: label, options: [("month", pages.things_monthly), ("year", pages.things_yearly)],
                chosen: values[field.name] ?? "month"
            ) { values[field.name] = $0 }
        case "category":
            FieldLabel(label)
            let chosen = values[field.name] ?? ""
            let known = categoryLooks.compactMap { pages.things_categories[$0.key] }
            let other = chosen.isEmpty || known.contains(chosen) ? [] : [chosen]
            ForEach([""] + known + other, id: \.self) { option in
                OptionRow(text: option.isEmpty ? pages.things_noCategory : option, on: option == chosen) {
                    values[field.name] = option
                }
            }
        case "date":
            DayField(label: label, value: typed(field.name), clearable: true)
        default:
            FieldLabel(label)
            PillField(
                hint: label, text: typed(field.name),
                keyboard: field.type == "money" || field.type == "number" ? .decimalPad : .default
            )
            .accessibilityIdentifier("field-\(field.name)")
        }
    }

    private func value(_ field: FormField) -> Value {
        let typed = (values[field.name] ?? "").trimmingCharacters(in: .whitespacesAndNewlines)
        switch field.type {
        case "times": return times.isEmpty ? .nothing : .list(times.map(Value.text))
        case "every": return .text(typed.isEmpty ? "month" : typed)
        default: break
        }
        if typed.isEmpty { return .nothing }
        switch field.type {
        case "money":
            guard let cents = centsOf(typed) else { return .nothing }
            let had = opened?.data["amount"]?["currency"]?.string ?? start.data["amount"]?["currency"]?.string
            return .object(["cents": .number(cents), "currency": .text(had ?? homeCurrency(words.language))])
        case "number":
            return Double(typed.replacingOccurrences(of: ",", with: ".")).map(Value.decimal) ?? .nothing
        case "texts":
            let parts = typed.split(separator: ",").map { $0.trimmingCharacters(in: .whitespaces) }
            return .list(parts.filter { !$0.isEmpty }.map(Value.text))
        default: return .text(typed)
        }
    }

    private func save() {
        guard let look else { return }
        var data: [String: Value] = [:]
        for field in look.fields {
            let one = value(field)
            if opened != nil || one != .nothing { data[field.name] = one }
        }
        // Where a new spending came from is not asked: what was not said aloud was written.
        if kind == "expense" && opened == nil { data["from"] = start.data["from"] ?? "written" }
        var thing: [String: Value] = [
            "title": .text(title.trimmingCharacters(in: .whitespaces)), "data": .object(data),
            "id": .text(opened?.id ?? newId()), "version": .number(Int64(opened?.version ?? 0)),
        ]
        if look.day != nil && day != opened?.day ?? "" { thing["date"] = .text(day) }
        if look.insists { thing["insist"] = .flag(insist) }
        if look.rings && ring != (opened?.ring != nil) { thing["ring"] = .flag(ring) }
        if opened == nil {
            thing["kind"] = .text(kind)
            if !start.list.isEmpty { thing["list"] = .text(start.list) }
            thing["everybody"] = start.everybody.map(Value.flag)
        }
        let command = Command.saveItem(thing)
        graph.tell { $0.write(command) }
        dismiss()
    }
}
