// The routines on a phone (web/src/routines/RoutinesPage.svelte): those there are, the ready ones, what the
// bots left for later and what is watched.
import AnarchyShared
import SwiftUI

/// How many ready ones are shown before all are asked for.
private let shownExamples = 3
/// What the address of a form begins with that is for a new one, with which ready one after it.
private let newOne = "new"
private let newWatchKey = "watch"

extension TeamState {
    /// The routines as the server has them, with what still waits to be sent.
    var routines: Listed<Routine>? {
        guard var listed = answer(Questions.routines) else { return nil }
        listed.list = listed.list.after(writes)
        return listed
    }
}

struct RoutinesScreen: View {
    @Environment(\.words) private var words
    @Environment(\.pages) private var pages
    let graph: Graph
    let way: Way
    @State private var all = false

    var body: some View {
        let team = graph.team
        let routines = team.routines
        let botless = team.bots.isEmpty
        VStack(spacing: 0) {
            Header(title: words.apps["rotinas"] ?? "") {
                if !team.watches && !botless {
                    AddButton(label: pages.routinesPage_add) { open(newOne) }
                        .accessibilityIdentifier("addRoutine")
                }
            }
            Listing(graph: graph, spacing: 12) {
                if let routines {
                    listed(routines, botless: botless)
                } else {
                    ProgressView().frame(maxWidth: .infinity)
                }
            }
        }
        // Anything that happens may have changed them: a run that ended, another device.
        .task(id: team.workspace) {
            graph.tell {
                $0.read(Questions.routines)
                $0.read(Questions.waits)
            }
        }
    }

    private func open(_ arg: String) {
        way.go(.form("rotinas", arg))
    }

    private func turn(_ routine: Routine, _ on: Bool) {
        var changed = routine
        changed.on = on
        let command = Command.putRoutine(planOf(changed))
        graph.tell { $0.write(command) }
    }

    @ViewBuilder
    private func listed(_ routines: Listed<Routine>, botless: Bool) -> some View {
        let team = graph.team
        // What is watched has a card of its own.
        let watches = routines.list.filter { $0.watch != nil }
        let others = routines.list.filter { $0.watch == nil }
        let waits = (team.answer(Questions.waits) ?? []).filter { wait in
            !team.writes.contains { $0.command.type == "cancelWait" && $0.command.fields["id"]?.string == wait.id }
        }
        if others.isEmpty {
            Text(botless ? words.noBot_title : pages.routinesPage_none).letters().foregroundStyle(Tint.muted)
        } else {
            TodayLine(graph: graph, routines: others)
        }
        ForEach(others) { card($0) }
        if !team.watches && !botless {
            HStack {
                Title(pages.routinesPage_examplesTitle, size: Letters.s16)
                    .frame(maxWidth: .infinity, alignment: .leading)
                PillButton(text: all ? pages.routinesPage_seeFewer : pages.routinesPage_seeAll, fill: .quiet, height: 44) {
                    all.toggle()
                }
            }
            Examples(
                examples: routineExamples.prefix(all ? routineExamples.count : shownExamples).map {
                    Example(
                        id: $0.key, name: exampleWords(pages, $0.key).name,
                        detail: briefWhen(words, pages, $0.when), color: $0.color)
                }
            ) { open("\(newOne):\($0)") }
        }
        if !waits.isEmpty {
            Title(pages.routinesPage_waitsTitle, size: Letters.s16)
            Note(pages.routinesPage_waitsNote)
            ForEach(waits) { waiting($0) }
        }
        if !botless && (!team.watches || !watches.isEmpty) {
            Card {
                Title(pages.watches_title, size: Letters.s16)
                if watches.isEmpty { Note(pages.watches_none) }
                ForEach(watches) { routine in
                    HStack(spacing: 12) {
                        Button {
                            open(routine.id)
                        } label: {
                            VStack(alignment: .leading, spacing: 2) {
                                Text(routine.name).letters(Letters.s15, .semibold).lineLimit(2)
                                Note(watchNote(words, pages, routine))
                            }
                            .frame(maxWidth: .infinity, minHeight: 52, alignment: .leading)
                            .contentShape(Rectangle())
                        }
                        .buttonStyle(.plain)
                        Knob(label: pages.routinesPage_turn(routine.name), on: routine.on) { turn(routine, $0) }
                            .disabled(team.watches)
                    }
                }
                if !team.watches {
                    PillButton(text: pages.watches_add, height: 44) { open(newWatchKey) }
                }
            }
        }
    }

    private func card(_ routine: Routine) -> some View {
        let bot = graph.team.agent(routine.agentId)
        let stands = standing(words, pages, routine)
        return Card(radius: 24) {
            HStack(spacing: 12) {
                Button {
                    open(routine.id)
                } label: {
                    HStack(spacing: 12) {
                        // What is off is greyed by its colours, so that its words stay readable.
                        BotFace(
                            shape: bot.shape, tone: tone(bot.color), size: 44,
                            state: routine.on ? routineState(routine) : .resting
                        )
                        .opacity(routine.on ? 1 : 0.6)
                        VStack(alignment: .leading, spacing: 0) {
                            Note(bot.name)
                            Text(routine.name)
                                .letters(Letters.s16, .semibold)
                                .foregroundStyle(routine.on ? Tint.ink : Tint.muted)
                                .lineLimit(2)
                        }
                        .frame(maxWidth: .infinity, alignment: .leading)
                    }
                    .contentShape(Rectangle())
                }
                .buttonStyle(.plain)
                Knob(label: pages.routinesPage_turn(routine.name), on: routine.on) { turn(routine, $0) }
                    .disabled(graph.team.watches)
            }
            Flow {
                Tag(
                    briefWhen(words, pages, routine.when), ink: routine.on ? Tint.blueInk : Tint.ink,
                    fill: routine.on ? Tint.blueSoft : Tint.field, art: Icons.alarmClock)
                Text(stands.said).letters(Letters.s13).foregroundStyle(inkOf(stands.tone)).frame(minHeight: 26)
            }
        }
    }

    private func waiting(_ wait: Wait) -> some View {
        let team = graph.team
        let until = momentSaid(words, pages, wait.until)
        return Card {
            Button {
                way.go(.chat(wait.conversationId, []))
            } label: {
                Faced(bot: team.agent(wait.agentId)) {
                    Text(wait.note).letters(Letters.s15, .semibold)
                    Note(about(wait))
                    Note(wait.when == nil ? until : pages.routinesPage_waitUntil(until))
                }
                .contentShape(Rectangle())
            }
            .buttonStyle(.plain)
            if !team.watches {
                PillButton(text: words.cancel, fill: .quiet, height: 44) {
                    let command = Command.cancelWait(wait.id)
                    graph.tell { $0.write(command) }
                }
            }
        }
    }

    private func about(_ wait: Wait) -> String {
        switch wait.when {
        case "page_answers", "page_changed":
            // The page by its name, without the scheme before it.
            let page = wait.of.range(of: "://").map { String(wait.of[$0.upperBound...]) } ?? wait.of
            return pages.routinesPage_watchingPage(page)
        case "file_exists", "file_changed": return pages.routinesPage_watchingFile(wait.of)
        default:
            let title = graph.team.workspace?.conversations.first { $0.id == wait.conversationId }?.title ?? ""
            return pages.routinesPage_waitIn(title).trimmingCharacters(in: .whitespaces)
        }
    }
}

/// The colour of the words about how something stands.
func inkOf(_ name: String) -> Color {
    switch name {
    case "orange": Tint.orangeInk
    case "green": Tint.greenInk
    case "red": Tint.redInk
    case "blue": Tint.blueInk
    case "violet": Tint.violetInk
    case "yellow": Tint.yellowInk
    case "pink": Tint.pinkInk
    default: Tint.muted
    }
}

/// The routines of today along a line, with where the day stands now.
private struct TodayLine: View {
    @Environment(\.words) private var words
    @Environment(\.pages) private var pages
    let graph: Graph
    let routines: [Routine]
    @State private var room = 0.0

    var body: some View {
        TimelineView(.everyMinute) { clock in
            let parts = Calendar.current.dateComponents([.hour, .minute], from: clock.date)
            let minutes = (parts.hour ?? 0) * 60 + (parts.minute ?? 0)
            let day = arrange(todayOf(routines, now: clock.date), now: minutes, room: room)
            let here = day.x(minutes)
            VStack(alignment: .leading, spacing: 6) {
                Flow {
                    Title(pages.routinesPage_today, size: Letters.s16)
                    Note(words.longDate(clock.date))
                }
                ScrollView(.horizontal, showsIndicators: false) {
                    VStack(alignment: .leading, spacing: 4) {
                        side(day, above: true)
                        ZStack(alignment: .leading) {
                            Capsule().fill(Tint.line).frame(width: max(0, day.width - 20), height: 4).offset(x: 20)
                            Capsule().fill(Tint.blue).frame(width: max(0, here - 20), height: 4).offset(x: 20)
                            Text(Days.time(at: Int64(clock.date.timeIntervalSince1970 * 1000)))
                                .letters(Letters.s13, .semibold)
                                .foregroundStyle(Tint.onStrong)
                                .lineLimit(1)
                                .minimumScaleFactor(0.5)
                                .frame(width: 56, height: 26)
                                .background(Tint.blue, in: Capsule())
                                .offset(x: here - 28)
                        }
                        .frame(width: day.width, alignment: .leading)
                        side(day, above: false)
                    }
                }
                .accessibilityLabel(pages.routinesPage_dayLine)
            }
            .padding(18)
            .frame(maxWidth: .infinity, alignment: .leading)
            .background(Tint.field, in: RoundedRectangle(cornerRadius: 26))
            .onGeometryChange(for: Double.self, of: { $0.size.width - 36 }) { room = $0 }
        }
        // The faces and names stand at fixed places, which larger letters would pile up.
        .dynamicTypeSize(...DynamicTypeSize.xxxLarge)
    }

    /// The bots of one side of the line: the name farther from it above, nearer below.
    private func side(_ day: DayOfRoutines, above: Bool) -> some View {
        ZStack(alignment: above ? .bottomLeading : .topLeading) {
            ForEach(day.placed.filter { $0.above == above }) { placed in
                let one = placed.moment
                let bot = graph.team.agent(one.agentId)
                let name = Text(one.name).letters(Letters.s13, .medium).lineLimit(1)
                VStack(spacing: 4) {
                    if above { name }
                    BotFace(shape: bot.shape, tone: tone(bot.color), size: 48, state: one.state)
                    if !above { name }
                    Text(String(format: "%d:%02d", one.minutes / 60, one.minutes % 60))
                        .letters(Letters.s12)
                        .foregroundStyle(Tint.muted)
                }
                .frame(width: 144)
                .offset(x: placed.x - 72)
                .accessibilityElement(children: .combine)
            }
        }
        .frame(width: day.width, alignment: above ? .bottomLeading : .topLeading)
        .frame(minHeight: 92, alignment: above ? .bottomLeading : .topLeading)
    }
}
