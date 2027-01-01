// What a thing of the agenda says when it is opened, and the form that makes or changes one.
import AnarchyShared
import SwiftUI

/// Only those that take events.
private let writable = "caldav"

struct EntrySheet: View {
    @Environment(\.words) var words
    @Environment(\.locale) var locale
    @Environment(\.dismiss) var dismiss
    let entry: Booked
    /// Whether it may be changed or taken out: what is only read may not.
    let canChange: Bool
    let change: () -> Void
    let takeOut: () -> Void

    var body: some View {
        SheetBox {
            HStack {
                Text(whenIs).letters(Letters.s13).foregroundStyle(Tint.muted)
                    .frame(maxWidth: .infinity, alignment: .leading)
                IconButton(art: Icons.x, label: words.close, size: 44) { dismiss() }
            }
            Title(entry.title, size: Letters.s18)
            if let place = entry.event?.place, !place.isEmpty { line(Icons.mapPin, place) }
            if let notes = entry.event?.notes ?? entry.item?.text, !notes.isEmpty { line(Icons.fileText, notes) }
            line(
                Icons.calendar,
                entry.event.map { words.agendaPage_calendarNamed($0.calendar) } ?? words.agendaPage_ours)
            if canChange {
                HStack(spacing: 8) {
                    PillButton(text: words.agendaPage_change, height: 44, wide: true, action: change)
                    PillButton(text: words.agendaPage_takeOut, height: 44, wide: true, action: takeOut)
                }
            }
        }
        // The sheet has no title written, so only its name says what opened.
        .accessibilityElement(children: .contain)
        .accessibilityLabel(words.agendaPage_details)
    }

    /// "Quinta, 14:00 às 15:00".
    private var whenIs: String {
        guard let date = Days.date(entry.day) else { return "" }
        let ahead = daysBetween(Days.text(Date()), entry.day)
        let day =
            switch ahead {
            case 0: words.agendaPage_today
            case 1: words.agendaPage_tomorrow
            case -6...6: words.weekday(date)
            default: words.shortDay(date)
            }
        let hours =
            entry.allDay
            ? words.agendaPage_allDay
            : words.agendaPage_between(clock(entry.startAt, locale: locale), clock(entry.endAt, locale: locale))
        return "\(day), \(hours)"
    }

    private func line(_ art: Art, _ text: String) -> some View {
        HStack(alignment: .top, spacing: 10) {
            Icon(art: art, ink: Tint.muted)
            Text(text).letters().frame(maxWidth: .infinity, alignment: .leading)
        }
    }
}

/// What a form of an event holds while it is filled in.
struct Draft {
    var title = ""
    /// The name of a calendar, or nothing for a reminder kept here.
    var calendar = ""
    var day = ""
    var from = ""
    var to = ""
    var place = ""
    var notes = ""

    init(_ entry: Booked?, calendars: [LinkedCalendar], first: String) {
        guard let entry else {
            calendar = calendars.first?.name ?? ""
            day = first
            return
        }
        title = entry.title
        calendar = entry.event?.calendar ?? ""
        day = entry.day
        if !entry.allDay {
            from = Draft.hour(entry.startAt)
            if entry.event != nil { to = Draft.hour(entry.endAt) }
        }
        place = entry.event?.place ?? ""
        notes = entry.event?.notes ?? entry.item?.text ?? ""
    }

    private static func hour(_ at: Int64) -> String {
        let parts = Calendar.current.dateComponents(
            [.hour, .minute], from: Date(timeIntervalSince1970: Double(at) / 1000))
        return String(format: "%02d:%02d", parts.hour ?? 0, parts.minute ?? 0)
    }

    func command(changing entry: Booked?) -> Command {
        let begins = from.isEmpty ? day : "\(day)T\(from)"
        let name = title.trimmingCharacters(in: .whitespacesAndNewlines)
        let said = notes.trimmingCharacters(in: .whitespacesAndNewlines)
        if calendar.isEmpty {
            var item: [String: Value] = [
                "title": .text(name), "text": .text(said), "date": .text(begins),
                "id": .text(entry?.item?.id ?? newId()), "version": .number(Int64(entry?.item?.version ?? 0)),
            ]
            if entry?.item == nil { item["kind"] = "reminder" }
            return .saveItem(item)
        }
        var event: [String: Value] = [
            "title": .text(name), "start": .text(begins),
            "place": .text(place.trimmingCharacters(in: .whitespacesAndNewlines)), "notes": .text(said),
        ]
        if !to.isEmpty && !from.isEmpty { event["end"] = .text("\(day)T\(to)") }
        if let id = entry?.event?.id { event["id"] = .text(id) } else { event["calendar"] = .text(calendar) }
        return .putEvent(event)
    }
}

/// `entry` is what is changed; without it something new is made, on `first` to begin with.
struct EventSheet: View {
    @Environment(\.words) var words
    @Environment(\.dismiss) var dismiss
    let graph: Graph
    let calendars: [LinkedCalendar]
    /// What it opened with, not what arrives while it is filled in.
    private let start: Booked?
    @State var draft: Draft

    init(graph: Graph, calendars: [LinkedCalendar], entry: Booked?, first: String) {
        self.graph = graph
        self.calendars = calendars.filter { $0.kind == writable }
        start = entry
        _draft = State(initialValue: Draft(entry, calendars: calendars.filter { $0.kind == writable }, first: first))
    }

    var body: some View {
        SheetBox(title: start == nil ? words.agendaPage_newTitle : words.agendaPage_changeTitle) {
            FieldLabel(words.form_name)
            PillField(hint: words.form_name, text: $draft.title)
                .accessibilityIdentifier("eventName")
                .onChange(of: draft.title) { _, title in
                    if title.count > titleMost { draft.title = String(title.prefix(titleMost)) }
                }
            if start == nil && !calendars.isEmpty {
                FieldLabel(words.agendaPage_where)
                ForEach(calendars) { one in
                    OptionRow(text: one.name, on: draft.calendar == one.name) { draft.calendar = one.name }
                }
                OptionRow(text: words.agendaPage_ours, on: draft.calendar.isEmpty) { draft.calendar = "" }
            }
            DayField(label: words.agendaPage_day, value: $draft.day)
            DayField(label: words.agendaPage_from, value: $draft.from, hour: true, clearable: true)
            if !draft.calendar.isEmpty {
                DayField(label: words.agendaPage_to, value: $draft.to, hour: true, clearable: true)
                FieldLabel(words.agendaPage_place)
                PillField(hint: words.agendaPage_place, text: $draft.place)
            }
            FieldLabel(words.agendaPage_notes)
            PillField(hint: words.agendaPage_notes, text: $draft.notes, lines: 4)
            if start?.event?.repeats == true {
                Text(words.agendaPage_repeats).letters(Letters.s13).foregroundStyle(Tint.muted)
            }
        } foot: {
            Submit(text: words.form_save) {
                let command = draft.command(changing: start)
                graph.tell { $0.write(command) }
                dismiss()
            }
            .disabled(draft.title.allSatisfy(\.isWhitespace) || draft.day.isEmpty)
            .accessibilityIdentifier("saveEvent")
        }
    }
}
