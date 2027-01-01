// What each widget shows, out of what is on the device: here which one, and those of the bots and their
// work. No bot is ever chosen for the person: with none chosen, a widget that needs one asks.

private let home = "#/"
private let newBot = "#/novo-bot"
let mostRows = 7
private let mostBots = 5
private let mostStages = 4
private let mostCards = 3

/// Requests of a kind a yes from where one is can answer. The others are read or done in the app.
public let answeredFromOutside: Set = ["read", "search", "edit", "command", "web", "tool", "ask", "press", "fill"]

/// Of those, the ones that send something.
let sending = "press"

func talk(to bot: String, _ start: String = "") -> Tap {
    .open("#/nova/\(bot)" + (start.isEmpty ? "" : "/\(start)"))
}

private func conversation(_ id: String) -> Tap { .open("#/conversa/\(id)") }

func opening(_ title: String, _ note: String, at place: String = home, art: Art? = nil, color: String = "ink")
    -> Glimpse
{
    .note(Glimpse.Note(title: title, note: note, tap: .open(place), art: art, color: color))
}

extension Words {
    /// The name of a widget, as the gallery of the system says it too.
    public func name(of widget: Glance) -> String {
        switch widget {
        case .ask: app_widgetName_ask
        case .bot: app_widgetName_bot
        case .team: app_widgetName_bots
        case .waiting: app_widgetName_waiting
        case .day: app_widgetName_day
        case .tasks: app_widgetName_tasks
        case .habit: app_widgetName_habit
        case .medicine: app_widgetName_medicine
        case .parcel: app_widgetName_parcel
        case .bill: app_widgetName_bill
        case .menu: app_widgetName_menu
        case .shopping: app_widgetName_shopping
        case .board: app_widgetName_board
        case .progress: app_widgetName_progress
        case .money: app_widgetName_money
        case .week: app_widgetName_week
        case .morning: app_widgetName_morning
        }
    }

    /// What the gallery says a widget is for.
    public func about(_ widget: Glance) -> String {
        switch widget {
        case .ask: app_widgetAbout_ask
        case .bot: app_widgetAbout_bot
        case .team: app_widgetAbout_bots
        case .waiting: app_widgetAbout_waiting
        case .day: app_widgetAbout_day
        case .tasks: app_widgetAbout_tasks
        case .habit: app_widgetAbout_habit
        case .medicine: app_widgetAbout_medicine
        case .parcel: app_widgetAbout_parcel
        case .bill: app_widgetAbout_bill
        case .menu: app_widgetAbout_menu
        case .shopping: app_widgetAbout_shopping
        case .board: app_widgetAbout_board
        case .progress: app_widgetAbout_progress
        case .money: app_widgetAbout_money
        case .week: app_widgetAbout_week
        case .morning: app_widgetAbout_morning
        }
    }
}

/// What the list of widgets of the system shows of one: its name and what it is for.
public func preview(of widget: Glance, _ words: any Words) -> Glimpse {
    opening(words.name(of: widget), words.about(widget))
}

public func glimpse(of widget: Glance, _ input: Input) -> Glimpse {
    let w = input.words
    guard let team = input.team else { return opening("anarchy", w.app_enterNote) }
    let bots = team.bots
    if widget.needsBot, team.workspace != nil, bots.isEmpty {
        return opening(w.app_noBotsTitle, w.app_noBotsNote, at: newBot)
    }
    let choice = input.chosen
    let bot = bots.first { $0.id == choice?.bot }
    let all = choice?.bot == allBots
    // Never chosen for them: it waits to be.
    let waits = widget.chooses != .none && bot == nil && !(widget.chooses == .oneOrAll && all)
    let ask = Glimpse.note(Glimpse.Note(title: w.name(of: widget), note: w.app_chooseNote, tap: .choose))
    if waits || (widget.asks && choice == nil) { return ask }
    let showsText = choice?.text != false
    let showsMoney = choice?.money == true
    switch widget {
    case .ask: return bot.map { asking(input, $0) } ?? ask
    case .bot: return bot.map { one(input, $0, showsText: showsText) } ?? ask
    case .team: return everyone(input, bots)
    case .waiting: return waiting(input, bot, showsText: showsText)
    case .day: return bot.map { day(input, $0) } ?? ask
    case .tasks: return tasks(input)
    case .habit: return habit(input)
    case .medicine: return medicine(input)
    case .parcel: return parcel(input)
    case .bill: return bill(input, showsMoney: showsMoney)
    case .menu: return menu(input)
    case .shopping: return shopping(input)
    case .board: return board(input, bot, showsText: showsText)
    case .progress: return progress(input, bot)
    case .money: return money(input, showsMoney: showsMoney)
    case .week: return week(input, showsMoney: showsMoney)
    case .morning: return morning(input, team)
    }
}

private func asking(_ input: Input, _ bot: Agent) -> Glimpse {
    let w = input.words
    let shortcuts = [
        Glimpse.Jump(label: w.app_photo, art: Icons.camera, color: "blue", tap: talk(to: bot.id, "foto")),
        Glimpse.Jump(label: w.app_expense, art: Icons.receipt, color: "green", tap: talk(to: bot.id, "gasto")),
        Glimpse.Jump(label: w.app_task, art: Icons.listChecks, color: "yellow", tap: talk(to: bot.id, "tarefa")),
        Glimpse.Jump(label: w.call_phone, art: Icons.phone, color: "violet", tap: .call(bot.id)),
    ]
    return .ask(
        Glimpse.Ask(
            face: Face(shape: bot.shape, color: bot.color, state: .listening), name: bot.name, line: w.ask,
            open: talk(to: bot.id), talk: talk(to: bot.id, "falar"), shortcuts: shortcuts))
}

private func latest(_ input: Input, _ bot: String) -> Tap {
    let talks = input.team?.workspace?.conversations.filter { $0.agentIds.contains(bot) } ?? []
    return talks.max { $0.updatedAt < $1.updatedAt }.map { conversation($0.id) } ?? talk(to: bot)
}

private func one(_ input: Input, _ bot: Agent, showsText: Bool) -> Glimpse {
    let face = input.bot(bot.id)
    let live = input.team?.workspace?.live.first { $0.activity.agentId == bot.id && $0.activity.state == "working" }
    let title = input.team?.workspace?.conversations.first { $0.id == live?.conversationId }?.title ?? ""
    let line = !title.isEmpty && showsText ? title : input.words.botState[face.state.rawValue] ?? ""
    let tone =
        switch face.state {
        case .working, .thinking, .done: "greenInk"
        case .waiting: "orangeInk"
        default: "muted"
        }
    return .one(Glimpse.One(face: face, name: bot.name, line: line, tone: tone, open: latest(input, bot.id)))
}

private func everyone(_ input: Input, _ bots: [Agent]) -> Glimpse {
    let waiting = input.team?.workspace?.requests.count ?? 0
    let named = bots.prefix(mostBots).map {
        Glimpse.Named(face: input.bot($0.id), name: $0.name, open: latest(input, $0.id))
    }
    return .team(Glimpse.Team(bots: named, waiting: waiting == 0 ? "" : input.words.app_waitingCount(waiting)))
}

private func waiting(_ input: Input, _ bot: Agent?, showsText: Bool) -> Glimpse {
    let w = input.words
    let requests = (input.team?.workspace?.requests ?? []).filter { bot == nil || $0.agentId == bot?.id }
    guard let request = requests.min(by: { $0.at < $1.at }) else {
        return opening(w.app_nothingWaits, w.about(.waiting), art: Icons.check, color: "green")
    }
    let name = input.team?.agent(request.agentId).name ?? ""
    let asked = wanting(request, name, w)
    let open = conversation(request.conversationId)
    var keys = [Glimpse.Press(label: w.app_readIt, tap: open)]
    if asked.answerable, showsText {
        keys.append(
            input.asked(request.approval.id)
                ? Glimpse.Press(label: w.sendingAnswer, tap: open, strong: true)
                : Glimpse.Press(
                    label: asked.sends ? w.send : w.authorize,
                    tap: .act(Act(deed: .yes, target: request.approval.id)), strong: true))
    }
    return .said(
        Glimpse.Said(
            face: input.bot(request.agentId), title: asked.title, line: showsText ? asked.about : w.app_unlockToRead,
            open: open,
            keys: keys, waits: true,
            locked: [w.app_waitsForYou(name)] + (requests.count > 1 ? [w.app_andMoreRequests(requests.count - 1)] : [])
        ))
}

/// The tasks of the board: those done count from Monday, as on the page.
private func cards(_ input: Input, _ bot: Agent?) -> [Item] {
    let monday = input.monday(of: input.today)
    return input.things("task").filter { task in
        (bot == nil || task.agentId == bot?.id) && task.doneAt.map { input.day(of: $0) >= monday } != false
    }
}

private func board(_ input: Input, _ bot: Agent?, showsText: Bool) -> Glimpse {
    let w = input.words
    let all = cards(input, bot)
    let stage = { (task: Item) in task.doneAt != nil ? "done" : task.stage ?? "todo" }
    let counts = stages.map { name in
        Glimpse.Tally(
            number: all.filter { stage($0) == name }.count, label: w.board_short[name] ?? "", marked: name == "waiting")
    }
    // Those waiting for the person first, then in their place on the page.
    let going = all.filter { ["waiting", "doing"].contains(stage($0)) }
        .sorted {
            (stage($0) != "waiting" ? 1 : 0, $0.position ?? "") < (stage($1) != "waiting" ? 1 : 0, $1.position ?? "")
        }
    let shown = going.compactMap { task -> Glimpse.Card? in
        guard let who = task.agentId else { return nil }
        let waits = stage(task) == "waiting"
        let progress = task.progress.map { w.app_ofTotal($0.done, $0.total) }
        return Glimpse.Card(
            face: input.bot(who), title: showsText ? task.title : w.app_unlockToRead,
            line: (waits ? nil : progress) ?? w.board_short[stage(task)] ?? "",
            tone: waits ? "orangeInk" : "greenInk", open: task.conversationId.map(conversation) ?? .open(home))
    }
    return .board(
        Glimpse.Board(
            title: w.name(of: .board), counts: counts, cards: Array(shown.prefix(mostCards)), open: .open(home),
            since: input.since))
}

private func progress(_ input: Input, _ bot: Agent?) -> Glimpse {
    let w = input.words
    let running = input.team?.workspace?.runs.last { run in
        run.state == "running" && (bot == nil || run.steps.contains { $0.agentId == bot?.id })
    }
    guard let run = running else {
        return opening(w.app_noRuns, w.about(.progress), art: Icons.check, color: "green")
    }
    // The window that shows: the step it is at, and those around it.
    let first = max(0, min(run.step - 1, run.steps.count - mostStages))
    let shown = run.steps.dropFirst(first).prefix(mostStages).map { step in
        let face = step.agentId.map { who in
            let bot = input.bot(who)
            return Face(shape: bot.shape, color: bot.color, state: stageState(step.state))
        }
        let title = step.title ?? ""
        let word = step.task.split(separator: " ").first.map(String.init) ?? ""
        return Glimpse.Stage(face: face, label: title.isEmpty ? word : title)
    }
    return .progress(
        Glimpse.Progress(
            title: run.name, count: w.app_ofTotal(min(run.step + 1, run.steps.count), run.steps.count),
            stages: Array(shown), open: conversation(run.conversationId)))
}

private func stageState(_ state: String) -> BotState {
    switch state {
    case "done": .done
    case "doing": .working
    case "waiting": .waiting
    default: .resting
    }
}
