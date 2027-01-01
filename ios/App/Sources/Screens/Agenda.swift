// The agenda on a phone: the days of a week, what the bots ask to mark and what is marked (web/src/agenda).
import AnarchyShared
import SwiftUI

private enum Open: Identifiable {
    case details(String)
    /// Nothing for something new.
    case writing(String?)
    case removing(String)

    var id: String {
        switch self {
        case .details(let id): "details \(id)"
        case .writing(let id): "writing \(id ?? "")"
        case .removing(let id): "removing \(id)"
        }
    }
}

struct AgendaScreen: View {
    let graph: Graph
    let way: Way
    @State var linking = false
    @State private var offering = false

    var body: some View {
        let team = graph.team
        let linked = team.workspace?.calendarOf.contains(team.me) == true
        let calendars = team.answer(Questions.calendars) ?? []
        VStack(spacing: 0) {
            if team.workspace == nil {
                Header(title: graph.words.apps["agenda"] ?? "")
                Spacer()
            } else if offering {
                LinkedOffers(graph: graph, mail: false) { offering = false }
            } else if linking || !linked {
                CalendarLink(
                    graph: graph, calendars: calendars, linked: linked, askForHelp: askForHelp,
                    done: { linking = false },
                    added: {
                        linking = false
                        offering = team.offers
                    })
            } else {
                Week(graph: graph, way: way, calendars: calendars) { linking = true }
            }
        }
        .task(id: team.workspace?.calendarRev) {
            if linked { graph.tell { $0.read(Questions.calendars) } }
        }
    }

    private func askForHelp() {
        way.ask(graph.team, graph.words.linking_calendarHelp)
    }
}

private struct Week: View {
    @Environment(\.words) private var words
    let graph: Graph
    let way: Way
    let calendars: [LinkedCalendar]
    let link: () -> Void
    @State private var weeks = 0
    /// The day the list begins at, when one of the strip was touched.
    @State private var from: String?
    @State private var open: Open?
    /// The whole month on screen, in place of the week.
    @State private var monthly = false
    @State private var months = 0

    /// The first day of the month on screen.
    private var month: String { Days.firstOfMonth(months: months) }

    private var days: [String] {
        if monthly { return Days.month(month) }
        let monday = Days.monday(weeks: weeks)
        return (0..<7).map { Days.adding($0, to: monday) }
    }

    private var listed: String {
        let days = days
        if let from, days.contains(from) { return from }
        if monthly { return months == 0 ? Days.text(Date()) : month }
        return weeks == 0 ? Days.text(Date()) : days[0]
    }

    var body: some View {
        let team = graph.team
        let days = days
        let listed = listed
        let question = Questions.days(days[0], days[days.count - 1])
        let agenda = (team.answer(question) ?? Agenda()).after(team.writes, bots: team.bots)
        let all = entries(of: agenda, calendars: calendars, unshown: graph.choices.unshown)
        let proposals = (team.workspace?.requests ?? []).filter {
            $0.approval.target == "calendar_put" && $0.approval.answer == nil
        }
        let shownDays = monthly ? [listed] : days.filter { $0 >= listed }
        let groups =
            shownDays
            .map { day in (day: day, entries: all.filter { $0.day <= day && $0.until >= day }) }
            .filter { !$0.entries.isEmpty }
        VStack(spacing: 0) {
            Header(title: words.apps["agenda"] ?? "") {
                if !team.watches {
                    AddButton(label: words.agendaPage_add) { open = .writing(nil) }
                        .accessibilityIdentifier("addEvent")
                }
            }
            Listing(graph: graph) {
                Segmented(
                    name: words.agendaPage_views_label,
                    options: [
                        (value: "week", text: words.agendaPage_views_week),
                        (value: "month", text: words.agendaPage_views_month),
                    ], chosen: monthly ? "month" : "week"
                ) { look(month: $0 == "month") }
                if monthly {
                    MonthHead(month: month) { turn($0) }
                } else {
                    Strip(days: days, listed: listed) { from = $0 }
                }
                ForEach(proposals, id: \.approval.id) { Proposal(graph: graph, request: $0) }
                if monthly {
                    MonthGrid(days: days, month: month, listed: listed, entries: all) { from = $0 }
                }
                if groups.isEmpty { Text(words.agendaPage_nothing).letters().foregroundStyle(Tint.muted) }
                ForEach(groups, id: \.day) { group in
                    VStack(alignment: .leading, spacing: 8) {
                        Heading(words.dayHeading(group.day))
                        ForEach(group.entries) { entry in
                            EntryRow(entry: entry) { open = .details(entry.id) }
                        }
                    }
                }
                if !monthly {
                    // With large letters each goes to a line of its own.
                    Flow {
                        PillButton(text: words.agendaPage_previousWeek, fill: .quiet, height: 44) { turn(-1) }
                        PillButton(text: words.agendaPage_nextWeek, fill: .quiet, height: 44) { turn(1) }
                    }
                }
                shown
            }
            Tabs(way: way, waiting: team.workspace?.requests.count ?? 0)
        }
        .task(id: "\(team.workspace?.calendarRev ?? 0) \(team.workspace?.itemsRev ?? 0) \(question.name)") {
            graph.tell { $0.read(question) }
        }
        .sheet(item: $open) { sheet($0, all, listed) }
    }

    private func turn(_ by: Int) {
        if monthly { months += by } else { weeks += by }
        from = nil
    }

    private func look(month: Bool) {
        monthly = month
        weeks = 0
        months = 0
        from = nil
    }

    /// Which calendars this device shows.
    private var shown: some View {
        Card(radius: 24) {
            HStack {
                Title(words.agendaPage_calendars, size: Letters.s16).frame(maxWidth: .infinity, alignment: .leading)
                if !graph.team.watches {
                    PillButton(text: words.agendaPage_linkAnother, fill: .quiet, height: 44, action: link)
                }
            }
            ForEach(Array(calendars.enumerated()), id: \.element.id) { at, one in
                calendar(one.id, one.name, calendarTones[at % calendarTones.count])
                if let error = one.error {
                    Text(words.linking_errors[error] ?? error).letters(Letters.s13).foregroundStyle(Tint.orangeInk)
                }
            }
            calendar(ourCalendar, words.agendaPage_ours, ourTone)
        }
    }

    private func calendar(_ id: String, _ name: String, _ tint: String) -> some View {
        Toggle(
            isOn: Binding(
                get: { !graph.choices.unshown.contains(id) },
                set: { on in
                    if on { graph.choices.unshown.remove(id) } else { graph.choices.unshown.insert(id) }
                })
        ) {
            HStack(spacing: 12) {
                Circle().fill(tone(tint)).frame(width: 10, height: 10)
                Text(name).letters()
            }
        }
        .tint(Tint.blue)
        .frame(minHeight: 48)
        // The whole line answers to a finger that looks for it by ear, not only the height of the switch.
        .contentShape(.accessibility, Rectangle())
    }

    @ViewBuilder
    private func sheet(_ open: Open, _ all: [Booked], _ listed: String) -> some View {
        switch open {
        case .details(let id):
            if let entry = all.first(where: { $0.id == id }) {
                EntrySheet(
                    entry: entry, canChange: canChange(entry), change: { self.open = .writing(id) },
                    takeOut: { self.open = .removing(id) })
            }
        case .writing(let id):
            EventSheet(graph: graph, calendars: calendars, entry: all.first { $0.id == id }, first: listed)
        case .removing(let id):
            if let entry = all.first(where: { $0.id == id }) {
                Confirm(
                    title: words.agendaPage_removeTitle(entry.title), text: words.agendaPage_removeText,
                    confirm: words.agendaPage_removeConfirm
                ) {
                    let command =
                        entry.item.map { Command.removeItem($0.id) } ?? Command.takeOut(entry.event?.id ?? "")
                    graph.tell { $0.write(command) }
                }
            }
        }
    }

    private func canChange(_ entry: Booked) -> Bool {
        !graph.team.watches && (entry.item != nil || entry.event?.editable == true)
    }
}

/// The seven days of the week, to begin the list at one of them.
private struct Strip: View {
    @Environment(\.words) private var words
    let days: [String]
    let listed: String
    let choose: (String) -> Void

    var body: some View {
        HStack(spacing: 4) {
            ForEach(days, id: \.self) { day in
                if let date = Days.date(day) {
                    let on = day == listed
                    let number = Days.calendar().component(.day, from: date)
                    Button {
                        choose(day)
                    } label: {
                        VStack(spacing: 0) {
                            Text(words.dayLetter(date))
                                .letters(Letters.s12)
                                .foregroundStyle(on ? Tint.onStrong : Tint.muted)
                            Text(String(number))
                                .letters(Letters.s16, .semibold)
                                .foregroundStyle(on ? Tint.onStrong : Tint.ink)
                        }
                        .frame(maxWidth: .infinity, minHeight: 60)
                        .background(on ? Tint.strong : .clear, in: RoundedRectangle(cornerRadius: 18))
                        .contentShape(RoundedRectangle(cornerRadius: 18))
                    }
                    .buttonStyle(.plain)
                    .accessibilityLabel("\(words.weekday(date)), \(number)")
                    .accessibilityAddTraits(on ? .isSelected : [])
                    .accessibilityShowsLargeContentViewer()
                }
            }
        }
        // Seven side by side have no room for letters larger than this.
        .dynamicTypeSize(...DynamicTypeSize.accessibility1)
        .accessibilityElement(children: .contain)
        .accessibilityLabel(words.agendaPage_days)
    }
}

/// A bot asks to mark, change or remove something: only yes or no.
private struct Proposal: View {
    @Environment(\.words) private var words
    @Environment(\.locale) private var locale
    let graph: Graph
    let request: Request

    var body: some View {
        if let asked = Proposed(request.approval.command ?? ""), let date = Days.date(asked.day) {
            let agent = graph.team.agent(request.agentId)
            let (question, yes) =
                switch asked.change {
                case .add: (words.agendaPage_mayAdd, words.agendaPage_yes["add"])
                case .change: (words.agendaPage_mayChange, words.agendaPage_yes["change"])
                case .remove: (words.agendaPage_mayRemove, words.agendaPage_yes["remove"])
                }
            let day = words.weekday(date).lowercased()
            let when = asked.at.map { words.agendaPage_at(day, clock($0, locale: locale)) } ?? day
            Card(edge: Tint.orange) {
                HStack(spacing: 12) {
                    BotFace(shape: agent.shape, tone: tone(agent.color), size: 44, state: .waiting)
                    VStack(alignment: .leading, spacing: 0) {
                        Text(question).letters(Letters.s16, .semibold)
                        Text("\(asked.title), \(when)")
                            .letters(Letters.s13, .medium)
                            .foregroundStyle(Tint.orangeInk)
                    }
                }
                Answers(graph: graph, approval: request.approval, pair: (yes ?? "", words.agendaPage_no))
            }
        }
    }
}

private struct EntryRow: View {
    @Environment(\.words) private var words
    @Environment(\.locale) private var locale
    let entry: Booked
    let open: () -> Void
    /// As wide as the letters ask, the same on every line.
    @ScaledMetric private var hour = 48.0

    var body: some View {
        Button(action: open) {
            HStack(spacing: 14) {
                Text(entry.allDay ? "" : clock(entry.startAt, locale: locale))
                    .letters(Letters.s15, .semibold)
                    .frame(width: hour, alignment: .leading)
                Capsule().fill(tone(entry.tone)).frame(width: 4, height: 36)
                VStack(alignment: .leading, spacing: 0) {
                    Text(entry.title).letters(Letters.s15, .semibold).lineLimit(1)
                    Text(detail).letters(Letters.s13).foregroundStyle(Tint.muted).lineLimit(1)
                }
                .frame(maxWidth: .infinity, alignment: .leading)
            }
            .padding(14)
            .boxed(radius: 20, shade: 0.06)
            .contentShape(RoundedRectangle(cornerRadius: 20))
        }
        .buttonStyle(.plain)
    }

    private var detail: String {
        if let item = entry.item { return item.kind == "task" ? words.agendaPage_task : words.agendaPage_reminder }
        if let place = entry.event?.place, !place.isEmpty { return place }
        return entry.allDay ? words.agendaPage_allDay : words.agendaPage_until(clock(entry.endAt, locale: locale))
    }
}
