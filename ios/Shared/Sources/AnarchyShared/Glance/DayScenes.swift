// The widgets of the numbers of the person and of what the morning brought.

private let noon = "12:00"
private let daysOfTheWeek = 7
/// In the order the numbers were chosen, as the approved drawing colours them.
private let weekColors = ["green", "violet", "orange"]
private let routinesPage = "#/rotinas"

private func part(_ done: Int64, of whole: Int64) -> Double {
    whole <= 0 ? 0 : min(1, max(0, Double(done) / Double(whole)))
}

func money(_ input: Input, showsMoney: Bool) -> Glimpse {
    let w = input.words
    let spent = input.spent
    let shown = showsMoney ? spent : nil
    let said = { (cents: Int64) in
        let currency = shown?.currency ?? ""
        return w.money(Amount(cents: cents, currency: currency.isEmpty ? homeCurrency(w.language) : currency))
    }
    let total = shown?.total ?? 0
    let ceiling = shown?.ceiling.flatMap { $0 > 0 ? $0 : nil }
    let over = ceiling.map { total > $0 } ?? false
    let note = ceiling.map { over ? w.app_overCeiling(said($0)) : w.app_ofCeiling(said($0)) } ?? ""
    return .money(
        Glimpse.Money(
            title: w.name(of: .money), amount: shown.map { said($0.total) } ?? "—", note: note, over: over,
            part: ceiling.map { part(total, of: $0) }, open: .open("#/"), since: input.since))
}

func week(_ input: Input, showsMoney: Bool) -> Glimpse {
    let w = input.words
    guard let numbers = input.week else {
        return opening(w.name(of: .week), w.about(.week), art: Icons.heartPulse, color: "red")
    }
    if numbers.isEmpty {
        // Chosen by saying it to the main bot, as "Mudar" of the web does.
        let choose = input.mainBot.map { talk(to: $0, "semana") } ?? .open("#/novo-bot")
        return .note(
            Glimpse.Note(
                title: w.name(of: .week), note: w.app_weekChoose, tap: choose, art: Icons.heartPulse, color: "red"))
    }
    let measures = zip(numbers, weekColors).map { number, color in
        let said = { (value: Int64) in
            number.currency.map { w.money(Amount(cents: value, currency: $0)) } ?? String(value)
        }
        let hidden = number.currency != nil && !showsMoney
        let counted = number.done.map { hidden ? "—" : w.offering_of(said($0), said(number.of)) }
        let value = counted ?? w.offering_uncounted
        return Glimpse.Measure(
            label: number.label, value: value,
            part: hidden ? 0 : number.done.map { part($0, of: number.of) } ?? 0, color: color)
    }
    let left = daysOfTheWeek - Days.weekday(input.today, input.calendar)
    return .week(
        Glimpse.Week(
            title: w.name(of: .week), line: w.app_daysLeft(left), numbers: measures, open: .open("#/"),
            since: input.since))
}

/// By the clock, before noon, and not one that only watches.
private func ofTheMorning(_ routine: Routine) -> Bool {
    routine.on && routine.watch == nil && routine.when.kind == "clock" && routine.when.monthDay == nil
        && routine.when.at < noon
}

/// What it wrote today, when it did.
private func wrote(_ routine: Routine, _ input: Input) -> Run? {
    routine.runs.first { $0.status == "done" && !$0.quiet && input.day(of: $0.at) == input.today }
}

func morning(_ input: Input, _ team: TeamState) -> Glimpse {
    let w = input.words
    let note = { (title: String, line: String, place: String) in
        opening(title, line, at: place, art: Icons.zap, color: "orange")
    }
    let name = w.name(of: .morning)
    guard let routines = input.routines else { return note(name, w.about(.morning), "#/") }
    // One whose bot is gone brings nothing any more.
    let known = Set(team.bots.map(\.id))
    let mornings = routines.filter { ofTheMorning($0) && known.contains($0.agentId) }
    if mornings.isEmpty { return note(w.app_noMorning, w.app_noMorningNote, routinesPage) }
    // The first of the day greets; what comes later in the morning is about something else.
    let first = mornings.sorted { $0.when.at < $1.when.at }.lazy
        .compactMap { routine in wrote(routine, input).map { (routine: routine, run: $0) } }.first
    guard let first else { return note(w.app_noSummaryToday, w.about(.morning), "#/") }
    let (routine, run) = first
    let bot = team.agent(routine.agentId)
    let latest = team.workspace?.conversations.first { $0.id == run.conversationId }?.latest ?? ""
    // Only what the bot itself said: the person may have answered since.
    let prefix = "\(bot.name): "
    let line = latest.hasPrefix(prefix) ? String(latest.dropFirst(prefix.count)) : routine.name
    let hear = input.heard.first { $0.title == routine.name && $0.agentId == routine.agentId }.map {
        Glimpse.Press(label: w.app_hear, tap: .hear($0.id), strong: true, art: Icons.volume)
    }
    let see = Glimpse.Press(label: w.app_seeDay, tap: .open("#/"), strong: hear == nil)
    let hour = Int(Days.time(at: run.at, input.calendar).prefix(2)) ?? 0
    return .said(
        Glimpse.Said(
            face: input.bot(bot.id), title: w.homePage_greeting(hour, team.myName), line: line, open: .open("#/"),
            keys: [hear, see].compactMap { $0 }, since: input.since))
}
