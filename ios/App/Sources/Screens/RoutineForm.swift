// One routine, made or changed by the simple form of the web (web/src/routines/RoutineForm.svelte, with
// WhenPicker, RoutineRules, WatchFields and RunList).
import AnarchyShared
import SwiftUI
import UIKit

private let intervals = [15, 30, 60, 120, 240, 360, 720, 1440]
private let daysAhead = 30
private let lookForMost = 120

struct RoutineScreen: View {
    @Environment(\.pages) private var pages
    @Environment(\.dismiss) private var dismiss
    let graph: Graph
    let way: Way
    /// The routine, or `new`, `new:` with the key of a ready one, or `watch`.
    let arg: String
    @State private var opened: Routine?

    var body: some View {
        let routines = graph.team.routines
        Group {
            if let routines, let opened {
                RoutineFields(graph: graph, way: way, routines: routines, opened: opened)
            } else {
                VStack {
                    Header(title: "")
                    ProgressView()
                    Spacer()
                }
            }
        }
        .task(id: routines != nil) {
            guard opened == nil else { return }
            if let found = begin(routines) {
                opened = found
            } else if routines != nil {
                // Removed here or elsewhere.
                dismiss()
            } else {
                graph.tell { $0.read(Questions.routines) }
            }
        }
    }

    private func begin(_ routines: Listed<Routine>?) -> Routine? {
        let (id, zone) = (newId(), TimeZone.current.identifier)
        if arg == "watch" { return newWatch(id, zone: zone) }
        let parts = arg.split(separator: ":").map(String.init)
        if parts.first == "new" {
            return parts.count > 1 ? readyRoutine(parts[1], id, zone: zone, pages) : newRoutine(id, zone: zone)
        }
        return routines?.list.first { $0.id == arg }
    }
}

private struct RoutineFields: View {
    @Environment(\.words) private var words
    @Environment(\.pages) private var pages
    @Environment(\.dismiss) private var dismiss
    let graph: Graph
    let way: Way
    let routines: Listed<Routine>
    let opened: Routine
    @State private var draft: Routine
    /// As it was opened or last saved.
    @State private var saved: Routine
    /// Told once: kept only while the form is open.
    @State private var address: CallAddress?
    @State private var failure = ""
    @State private var replacing = false
    /// The limit of a price as typed: a number half written is no limit yet.
    @State private var typed: String

    init(graph: Graph, way: Way, routines: Listed<Routine>, opened: Routine) {
        self.graph = graph
        self.way = way
        self.routines = routines
        self.opened = opened
        _draft = State(initialValue: opened)
        _saved = State(initialValue: opened)
        let limit = opened.watch?.below.map { (Decimal($0.cents) / 100).formatted(.number.grouping(.never)) }
        _typed = State(initialValue: limit ?? "")
    }

    private var routine: Routine? { routines.list.first { $0.id == draft.id } }
    private var dirty: Bool { draft != saved }
    private var flows: [SavedFlow] { (graph.team.answer(Questions.flows) ?? []).filter { !$0.proposed } }

    private var complete: Bool {
        let who = draft.flowId.map { !$0.isEmpty } ?? !draft.agentId.isEmpty
        return !draft.name.trimmingCharacters(in: .whitespaces).isEmpty
            && !draft.task.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty && who
    }

    var body: some View {
        SideForm(
            way: way, nameLabel: pages.routinesPage_name, name: $draft.name, dirty: dirty, blocked: !complete,
            failure: failure.isEmpty ? graph.team.denied.map { words.refusal[$0] ?? $0 } ?? "" : failure,
            takesPart: !graph.team.watches, save: { save() },
            run: routine == nil ? nil : (pages.routinesPage_runNow, runNow),
            removal: routine.map { one in
                Removal(name: one.name, text: pages.routinesPage_removeText) {
                    let command = Command.removeRoutine(one.id)
                    graph.tell { $0.write(command) }
                    dismiss()
                }
            }
        ) {
            if routine == nil && draft.watch == nil && !graph.team.watches {
                WriteCard(graph: graph, what: "routine", hint: pages.write_routine, told: told, use: use)
            }
            fields
            if draft.when.kind == "call" { callAddress }
            if let runs = routine?.runs, !runs.isEmpty {
                Note(pages.routinesPage_latest)
                ForEach(Array(runs.enumerated()), id: \.offset) { run($0.element) }
            }
        }
        .task { graph.tell { $0.read(Questions.flows) } }
        .sheet(isPresented: $replacing) {
            SheetBox {
                Title(pages.routinesPage_newAddressTitle, size: Letters.s18)
                Text(pages.routinesPage_newAddressText).letters().foregroundStyle(Tint.muted)
                Submit(text: pages.routinesPage_newAddress) {
                    replacing = false
                    makeAddress()
                }
                PillButton(text: words.cancel, fill: .quiet, wide: true) { replacing = false }
            }
        }
    }

    /// Saves it and, when asked, runs it at once.
    private func save(andRun: Bool = false) {
        guard complete else { return }
        var plan = draft
        plan.name = plan.name.trimmingCharacters(in: .whitespaces)
        // The switch of the list may have changed it meanwhile.
        plan.on = routine?.on ?? true
        let needsAddress = plan.when.kind == "call" && (routine == nil || saved.when.kind != "call")
        draft = plan
        saved = plan
        failure = ""
        let put = Command.putRoutine(planOf(plan))
        let start = Command.runRoutine(plan.id)
        graph.tell {
            $0.write(put)
            if andRun { $0.write(start) }
            $0.read(Questions.routines)
        }
        if needsAddress { makeAddress() }
    }

    private func runNow() {
        if dirty { return save(andRun: true) }
        let start = Command.runRoutine(draft.id)
        graph.tell {
            $0.write(start)
            $0.read(Questions.routines)
        }
    }

    private func makeAddress() {
        guard let session = graph.session else { return }
        let id = draft.id
        Task {
            let (made, reason) = await session.callAddress(id)
            address = made
            failure = reason.map { words.refusal[$0] ?? $0 } ?? ""
        }
    }

    private func told(_ form: Value) -> Told? {
        guard let at = form["when"]?.read(When.self) else { return nil }
        return Told(
            agentId: form["agentId"]?.string ?? "", line: describeWhen(words, pages, at),
            does: form["name"]?.string ?? "")
    }

    private func use(_ form: Value) {
        draft.flowId = nil
        draft.name = form["name"]?.string ?? ""
        draft.agentId = form["agentId"]?.string ?? ""
        draft.task = form["task"]?.string ?? ""
        if let at = form["when"]?.read(When.self) { draft.when = at }
    }

    @ViewBuilder
    private var fields: some View {
        // A watch is told by a bot: it runs no flow.
        if draft.watch == nil {
            Named(pages.routinesPage_target)
            Segmented(
                name: pages.routinesPage_target,
                options: [("agent", pages.routinesPage_targets_agent), ("flow", pages.routinesPage_targets_flow)],
                chosen: draft.flowId == nil ? "agent" : "flow"
            ) { target in
                draft.flowId = target == "flow" ? flows.first?.id ?? "" : nil
                // A flow always tells how it ended.
                if target == "flow" { draft.onlyNews = false }
            }
        } else if draft.check != nil {
            watchFields
        }
        if let flow = draft.flowId {
            Named(pages.routinesPage_flow)
            Pick(
                name: pages.routinesPage_flow,
                options: flows.isEmpty ? [("", pages.routinesPage_noFlows)] : flows.map { ($0.id, $0.name) },
                chosen: flow
            ) { draft.flowId = $0 }
        } else {
            Named(pages.routinesPage_who)
            BotPick(team: graph.team, name: pages.routinesPage_who, chosen: $draft.agentId)
        }
        let asked = draft.flowId == nil ? pages.routinesPage_task : pages.routinesPage_request
        Named(asked)
        PillField(hint: pages.routinesPage_taskPlaceholder, asks: asked, text: $draft.task, lines: 6)
            .accessibilityIdentifier("routineTask")
        Named(pages.routinesPage_when)
        whenFields
        Named(pages.routinesPage_where)
        Pick(
            name: pages.routinesPage_where,
            options: [("same", pages.routinesPage_places_same), ("new", pages.routinesPage_places_new)],
            chosen: draft.where
        ) { draft.where = $0 }
        rules
    }

    @ViewBuilder
    private var whenFields: some View {
        Segmented(
            name: pages.routinesPage_when,
            options: [
                ("clock", pages.routinesPage_kinds_clock), ("every", pages.routinesPage_kinds_every),
                ("call", pages.routinesPage_kinds_call),
            ],
            chosen: draft.when.kind
        ) { draft.when = startOf($0) }
        switch draft.when.kind {
        case "clock":
            let monthly = draft.when.monthDay != nil
            Flow(spacing: 2) {
                ForEach(1...7, id: \.self) { day($0) }
            }
            .opacity(monthly ? 0.4 : 1)
            .disabled(monthly)
            DayField(label: pages.routinesPage_time, value: $draft.when.at, hour: true)
            Pick(
                name: pages.routinesPage_monthDay,
                options: [("", pages.routinesPage_byWeek)]
                    + (1...31).map { (String($0), pages.routinesPage_dayOfMonth(String($0))) },
                chosen: draft.when.monthDay.map(String.init) ?? ""
            ) { draft.when.monthDay = Int($0) }
        case "every":
            let every = draft.when.minutes
            Pick(
                name: pages.routinesPage_interval,
                options: (intervals.contains(every) ? intervals : intervals + [every])
                    .map { (String($0), pages.interval($0)) },
                chosen: String(every)
            ) { draft.when.minutes = Int($0) ?? every }
        default:
            Note(pages.routinesPage_callHint)
        }
    }

    private func day(_ number: Int) -> some View {
        let on = draft.when.days.contains(number)
        return Button {
            draft.when.days = on ? draft.when.days.filter { $0 != number } : (draft.when.days + [number]).sorted()
        } label: {
            Text(words.dayName(number, .narrow))
                .letters(Letters.s12)
                .foregroundStyle(on ? Tint.onStrong : Tint.muted)
                .frame(width: 40, height: 40)
                .background(on ? Tint.strong : Tint.field, in: Circle())
                .frame(width: 48, height: 48)
                .contentShape(Circle())
        }
        .buttonStyle(.plain)
        .dynamicTypeSize(...DynamicTypeSize.xxxLarge)
        .accessibilityLabel(words.dayName(number))
        .accessibilityAddTraits(on ? .isSelected : [])
    }

    /// What a watch looks at: its page and what matters there. News has no page: the task says what to look for.
    @ViewBuilder
    private var watchFields: some View {
        if let watch = draft.watch, let check = draft.check {
            Named(pages.watches_kind)
            Segmented(
                name: pages.watches_kind,
                options: [("price", pages.watches_kinds_price), ("page", pages.watches_kinds_page)],
                chosen: watch.kind
            ) {
                draft.watch?.kind = $0
                draft.watch?.below = nil
            }
            Named(pages.watches_address)
            PillField(
                hint: pages.routinesPage_pagePlaceholder, asks: pages.watches_address,
                text: Binding(get: { check.of }, set: { draft.check?.of = $0 }), keyboard: .URL)
            Named(pages.watches_lookFor)
            PillField(
                hint: "", asks: pages.watches_lookFor,
                text: Binding(
                    get: { watch.lookFor ?? "" },
                    set: { draft.watch?.lookFor = $0.isEmpty ? nil : String($0.prefix(lookForMost)) }))
            if watch.kind == "price" {
                Named(pages.watches_limit)
                PillField(hint: "", asks: pages.watches_limit, text: $typed, keyboard: .decimalPad)
                    .onChange(of: typed) { _, written in
                        let cents = centsOf(written).flatMap { $0 > 0 ? $0 : nil }
                        // The currency of who reads, for a limit that has none yet.
                        let currency = watch.below?.currency ?? homeCurrency(words.language)
                        draft.watch?.below = cents.map { Price(cents: $0, currency: currency) }
                    }
            }
        }
    }

    @ViewBuilder
    private var rules: some View {
        // A flow always tells how it ended, and a watch only what changed.
        if draft.flowId == nil && draft.watch == nil {
            SwitchLine(label: pages.routinesPage_onlyNews, on: $draft.onlyNews)
            Note(pages.routinesPage_onlyNewsHelp)
            if graph.team.workspace?.calls == true {
                SwitchLine(label: pages.routinesPage_ringMe, on: $draft.ring)
                Note(pages.routinesPage_ringMeHelp)
            }
        }
        if draft.watch == nil { checkFields }
        Named(pages.routinesPage_until)
        Pick(
            name: pages.routinesPage_until,
            options: [("forever", pages.routinesPage_forever), ("day", pages.routinesPage_untilDay)],
            chosen: draft.until == nil ? "forever" : "day"
        ) { chosen in
            draft.until = chosen == "day" ? Days.adding(daysAhead, to: Days.text(Date())) : nil
        }
        if draft.until != nil {
            DayField(
                label: pages.routinesPage_lastRunDay,
                value: Binding(get: { draft.until ?? "" }, set: { draft.until = $0 }))
            Note(pages.routinesPage_untilHelp)
        }
    }

    /// What is looked at by code before it runs.
    @ViewBuilder
    private var checkFields: some View {
        let check = draft.check
        Named(pages.routinesPage_check)
        Pick(
            name: pages.routinesPage_check,
            options: [
                ("", pages.routinesPage_noCheck), ("item_done", pages.routinesPage_checks_item_done),
                ("conversation_ended", pages.routinesPage_checks_conversation_ended),
                ("file_exists", pages.routinesPage_checks_file_exists),
                ("file_changed", pages.routinesPage_checks_file_changed),
                ("page_answers", pages.routinesPage_checks_page_answers),
                ("page_changed", pages.routinesPage_checks_page_changed),
            ],
            chosen: check?.when ?? ""
        ) { chosen in
            // The same thing watched another way keeps what was said of it.
            let of = check.flatMap { watched[$0.when] == watched[chosen] ? $0.of : nil } ?? ""
            draft.check = chosen.isEmpty ? nil : Check(when: chosen, of: of)
        }
        if let check, let what = watched[check.when] {
            let of = Binding(get: { check.of }, set: { draft.check?.of = $0 })
            switch what {
            case "task":
                let tasks = (graph.team.answer(Questions.waiting("task")) ?? []).map { ($0.id, $0.title) }
                // What is chosen and can no longer be listed stays chosen.
                let gone =
                    of.wrappedValue.isEmpty || tasks.contains { $0.0 == of.wrappedValue }
                    ? [] : [(of.wrappedValue, pages.routinesPage_otherTask)]
                Pick(name: pages.routinesPage_chooseTask, options: gone + tasks, chosen: check.of) {
                    of.wrappedValue = $0
                }
                .task { graph.tell { $0.read(Questions.waiting("task")) } }
            case "conversation":
                Pick(
                    name: pages.routinesPage_chooseConversation, options: titles(with: check.of).map { ($0, $0) },
                    chosen: check.of
                ) { of.wrappedValue = $0 }
            default:
                let page = what == "page"
                let hint = page ? pages.routinesPage_pagePlaceholder : pages.routinesPage_filePlaceholder
                PillField(hint: hint, text: of, keyboard: page ? .URL : .default)
            }
            Note(pages.routinesPage_checkHelp(check.when.hasSuffix("_changed") ? "true" : ""))
        }
    }

    /// The titles of the conversations, each once, with the one already chosen.
    private func titles(with chosen: String) -> [String] {
        var found: [String] = []
        for title in (graph.team.workspace?.conversations.map(\.title) ?? []) + [chosen]
        where !title.isEmpty && !found.contains(title) {
            found.append(title)
        }
        return found
    }

    /// The address of one called from outside, and its secret, shown once.
    @ViewBuilder
    private var callAddress: some View {
        if let address {
            Card {
                Note(pages.routinesPage_shownOnce, ink: Tint.orangeInk)
                kept(pages.routinesPage_address, address.url)
                kept(pages.routinesPage_secret, address.secret)
            }
            .privacySensitive()
        } else if routine != nil && !dirty {
            PillButton(text: pages.routinesPage_newAddress) { replacing = true }
        } else {
            Note(pages.routinesPage_saveFirst)
        }
        if !routines.public { Note(pages.routinesPage_onlyHere, ink: Tint.orangeInk) }
    }

    /// Something to be taken to the service that calls, by a button.
    @ViewBuilder
    private func kept(_ label: String, _ text: String) -> some View {
        Note(label)
        HStack(spacing: 8) {
            Text(text).letters(Letters.s13, mono: true).lineLimit(3).frame(maxWidth: .infinity, alignment: .leading)
            IconButton(art: Icons.copy, label: "\(words.copy): \(label)", size: 44) {
                UIPasteboard.general.setItems(
                    [["public.utf8-plain-text": text]], options: [.localOnly: true])
            }
        }
    }

    /// One of the runs there were; a quiet one left nothing to be opened.
    private func run(_ run: Run) -> some View {
        let dot: Color =
            switch run.status {
            case "running": Tint.blue
            case "waiting", "limit", "paused": Tint.orangeInk
            case "done": Tint.greenInk
            case "failed": Tint.red
            default: Tint.outline
            }
        let lasted = run.status == "done" ? run.tookMs.map { took($0, locale: words.locale) } : nil
        return Button {
            way.go(.chat(run.conversationId, []))
        } label: {
            HStack(spacing: 10) {
                Circle().fill(dot).frame(width: 8, height: 8)
                Text(momentSaid(words, pages, run.at))
                    .letters(Letters.s13)
                    .frame(maxWidth: .infinity, alignment: .leading)
                Note(run.quiet ? pages.routinesPage_quiet : lasted ?? statusSaid(pages, run.status))
            }
            .frame(minHeight: 44)
            .contentShape(Rectangle())
        }
        .buttonStyle(.plain)
        .disabled(run.quiet)
    }
}

/// Who does it, of the bots of the team. One already chosen stays in the list after it retired.
struct BotPick: View {
    @Environment(\.pages) private var pages
    let team: TeamState
    let name: String
    @Binding var chosen: String

    var body: some View {
        let gone = !chosen.isEmpty && !team.bots.contains { $0.id == chosen }
        let bots = team.bots + (gone ? [team.agent(chosen)] : [])
        HStack(spacing: 10) {
            if !chosen.isEmpty {
                let bot = team.agent(chosen)
                BotFace(shape: bot.shape, tone: tone(bot.color), size: 24)
            }
            Pick(name: name, options: bots.map { ($0.id, $0.name) }, chosen: chosen, unchosen: pages.chooseBot) {
                chosen = $0
            }
        }
    }
}
