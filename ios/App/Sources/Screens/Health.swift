// Health on a phone (web/src/things/HealthPage.svelte): the doses of today, the next visit, a measure over
// the week and how the person felt.
import AnarchyShared
import SwiftUI

private let healthKinds = ["medicine", "appointment", "health"]
private let feltShown = 4
/// The most a day of the week is raised above the lowest one.
private let chartRise = 60.0
private let chartFloor = 20.0
private let morningEnd = 12

struct HealthScreen: View {
    @Environment(\.words) private var words
    @Environment(\.pages) private var pages
    let graph: Graph
    let way: Way
    @State private var writing: Writing?
    @State private var readings = false

    private var today: String { Days.text(Date()) }

    var body: some View {
        let team = graph.team
        let noted = things("health", Questions.things("health"))
        let week = weekOf(noted, today: today)
        VStack(spacing: 0) {
            Header(title: words.apps["saude"] ?? "") {
                if !team.watches {
                    AddButton(label: pages.things_note) { add() }.accessibilityIdentifier("addHealth")
                }
            }
            Listing(graph: graph, spacing: 12) { content(noted, week) }
        }
        .task(id: team.workspace?.itemsRev) {
            graph.tell {
                $0.read(Questions.things("medicine"))
                $0.read(Questions.waiting("appointment"))
                $0.read(Questions.things("health"))
            }
        }
        .sheet(item: $writing) { ThingForm(graph: graph, writing: $0) }
        .sheet(isPresented: $readings) {
            if let week {
                SheetBox(title: pages.things_lastDays(week.measure)) {
                    Text(
                        pages.things_between(
                            written(week.lowest), written(week.highest),
                            week.measure.range(of: "press", options: .caseInsensitive) != nil, week.last.title,
                            lastWhen(week))
                    )
                    .letters()
                    .foregroundStyle(Tint.muted)
                    chart(week)
                }
            }
        }
        .privacySensitive()
    }

    private func things(_ kind: String, _ question: Question<[Item]>) -> [Item] {
        graph.team.things([question]).filter { $0.kind == kind }
    }

    private func add(_ kind: String = "medicine", _ title: String = "") {
        writing = Writing(kinds: [kind] + healthKinds.filter { $0 != kind }, start: Begun(title: title))
    }

    private func change(_ item: Item) {
        if !graph.team.watches { writing = Writing(kinds: [item.kind], item: item) }
    }

    private func dayOf(_ item: Item) -> String {
        item.day.map { dayLabel(words, pages, $0, today: today) } ?? ""
    }

    private func lastWhen(_ week: MeasuredWeek) -> String {
        let said = dayOf(week.last).lowercased(with: words.locale)
        let early =
            week.last.dueAt.map {
                Calendar.current.component(.hour, from: Date(timeIntervalSince1970: Double($0) / 1000)) < morningEnd
            } == true
        return early ? "\(said) \(pages.things_early)" : said
    }

    @ViewBuilder
    private func content(_ noted: [Item], _ week: MeasuredWeek?) -> some View {
        let team = graph.team
        let taken = things("medicine", Questions.things("medicine"))
        let next = things("appointment", Questions.waiting("appointment"))
            .filter { $0.doneAt == nil && ($0.day ?? "") >= today }
            .min { ($0.day ?? "", $0.dueAt ?? 0) < ($1.day ?? "", $1.dueAt ?? 0) }
        let doses = taken.filter { medicine in
            medicine.takenOn(today) && !medicine.doses(today).isEmpty
                && medicine.doneAt.map { Days.text(at: $0) == today } != false
        }
        let felt = Array(noted.filter { $0.value == nil }.sorted { ($0.day ?? "") > ($1.day ?? "") }.prefix(feltShown))
        let answered =
            team.answer(Questions.things("medicine")) != nil && team.answer(Questions.waiting("appointment")) != nil
            && team.answer(Questions.things("health")) != nil
        let nothing = answered && taken.isEmpty && next == nil && noted.isEmpty
        if nothing && !team.watches {
            let names = pages.things_healthExamples_name
            Heading(pages.things_examplesTitle)
            Examples(
                examples: names.indices.map {
                    Example(id: names[$0], name: names[$0], detail: pages.things_healthExamples_detail[$0], color: "red")
                }
            ) { name in
                if let at = names.firstIndex(of: name) {
                    let kind = pages.things_healthExamples_kind[at]
                    add(kind, kind == "health" ? "" : name)
                }
            }
        }
        if !doses.isEmpty {
            Heading(pages.things_todayMedicines)
            Card {
                ForEach(doses) { dose($0) }
            }
        }
        if let next { visit(next) }
        if let week { measure(week) }
        if !felt.isEmpty {
            Heading(pages.things_felt)
            Card {
                ForEach(felt) { one in
                    Button {
                        change(one)
                    } label: {
                        VStack(alignment: .leading, spacing: 2) {
                            Text(one.title).letters(Letters.s16).lineLimit(2)
                            Note(dayOf(one))
                        }
                        .frame(maxWidth: .infinity, minHeight: 52, alignment: .leading)
                        .contentShape(Rectangle())
                    }
                    .buttonStyle(.plain)
                }
            }
        }
        if !team.watches && !nothing {
            PillButton(text: pages.things_prepareForDoctor, wide: true) {
                way.ask(team, pages.things_doctorRequest)
            }
        }
        Note(pages.things_notDiagnosis)
    }

    private func dose(_ medicine: Item) -> some View {
        Flow(spacing: 10) {
            Button {
                change(medicine)
            } label: {
                VStack(alignment: .leading, spacing: 2) {
                    Text(medicine.title).letters(Letters.s15, .semibold).lineLimit(2)
                    Note(medicine.field("dose")).lineLimit(2)
                }
                .frame(minHeight: 44)
                .contentShape(Rectangle())
            }
            .buttonStyle(.plain)
            ForEach(medicine.doses(today), id: \.time) { one in
                chip(medicine, one)
            }
        }
    }

    /// One time of a medicine: green and checked once taken.
    private func chip(_ medicine: Item, _ dose: Dose) -> some View {
        Button {
            let command = Command.finishItem(medicine.id, done: !dose.taken, at: dose.time)
            graph.tell { $0.write(command) }
        } label: {
            HStack(spacing: 8) {
                if dose.taken { Icon(art: Icons.check, ink: Tint.greenInk, size: 16) }
                Text(clockSaid(dose.time))
                    .letters(Letters.s15, .medium)
                    .foregroundStyle(dose.taken ? Tint.greenInk : Tint.ink)
            }
            .padding(.horizontal, 14)
            .frame(minHeight: 48)
            .background(dose.taken ? Tint.greenSoft : .clear, in: Capsule())
            .overlay { Capsule().strokeBorder(dose.taken ? .clear : Tint.outline) }
            .contentShape(Capsule())
        }
        .buttonStyle(.plain)
        .disabled(graph.team.watches)
        .accessibilityLabel(pages.things_doseNamed(medicine.title, clockSaid(dose.time)))
        .accessibilityAddTraits(dose.taken ? .isSelected : [])
    }

    @ViewBuilder
    private func visit(_ visit: Item) -> some View {
        let at = visit.dueAt.map { ", \(Days.time(at: $0))" } ?? ""
        Heading(pages.things_nextVisit)
        Button {
            change(visit)
        } label: {
            Card {
                HStack(spacing: 12) {
                    Tile(art: Icons.calendar, tone: "red")
                    VStack(alignment: .leading, spacing: 2) {
                        Text(visit.title).letters(Letters.s16, .medium).lineLimit(2)
                        Note([dayOf(visit) + at, visit.field("bring")].filter { !$0.isEmpty }.joined(separator: ". "))
                            .lineLimit(3)
                    }
                    .frame(maxWidth: .infinity, alignment: .leading)
                }
            }
        }
        .buttonStyle(.plain)
    }

    @ViewBuilder
    private func measure(_ week: MeasuredWeek) -> some View {
        Heading(pages.things_measureName(week.measure))
        Button {
            readings = true
        } label: {
            Card {
                HStack {
                    VStack(alignment: .leading, spacing: 2) {
                        Text(week.last.title).letters(Letters.s16, .medium)
                        Note(pages.things_lastAndRange(lastWhen(week), written(week.lowest), written(week.highest)))
                    }
                    .frame(maxWidth: .infinity, alignment: .leading)
                    Icon(art: Icons.chevronRight, ink: Tint.muted, size: 20)
                }
            }
        }
        .buttonStyle(.plain)
    }

    /// The seven days, each reading as high as it is between the lowest and the highest.
    private func chart(_ week: MeasuredWeek) -> some View {
        HStack(alignment: .bottom, spacing: 4) {
            ForEach(week.days) { day in
                let isToday = day.day == today
                let weekday = Days.date(day.day).map { words.dayName(Days.weekday(Days.text($0)), .short) } ?? ""
                let name = isToday ? pages.things_today : weekday
                let value = day.reading?.value.map { written($0) } ?? ""
                Button {
                    if let reading = day.reading {
                        readings = false
                        change(reading)
                    }
                } label: {
                    VStack(spacing: 6) {
                        Spacer(minLength: 0)
                        if let reading = day.reading {
                            Text(value).letters(Letters.s13).foregroundStyle(isToday ? Tint.ink : Tint.muted)
                            Circle().fill(isToday ? Tint.blue : Tint.outline).frame(width: 16, height: 16)
                            Color.clear.frame(height: chartFloor + week.height(of: reading) * chartRise)
                        }
                        Text(name).letters(Letters.s13).foregroundStyle(Tint.muted)
                    }
                    .lineLimit(1)
                    .minimumScaleFactor(0.6)
                    .frame(maxWidth: .infinity, minHeight: 152)
                    .contentShape(Rectangle())
                }
                .buttonStyle(.plain)
                .disabled(day.reading == nil)
                .accessibilityLabel(
                    [value, name, day.reading?.title ?? ""].filter { !$0.isEmpty }.joined(separator: ", "))
            }
        }
        .dynamicTypeSize(...DynamicTypeSize.xxxLarge)
    }
}
