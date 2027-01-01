// The widgets of the things kept and of the days.

private func looks(of kind: String) -> (art: Art, color: String) {
    switch kind {
    case "appointment": (Icons.users, "pink")
    case "reminder": (Icons.bell, "blue")
    case "bill": (Icons.receipt, "green")
    case "parcel": (Icons.package, "orange")
    default: (Icons.calendar, "red")
    }
}

private func mark(_ input: Input, _ task: Item) -> Glimpse.Mark {
    let done = task.doneAt != nil
    let act = Act(deed: done ? .undone : .done, target: task.id, kind: task.kind, version: task.version)
    // One that comes back is taken back only in the app.
    return Glimpse.Mark(
        title: task.title, done: done, end: task.dueAt.map { clock(Days.time(at: $0, input.calendar)) } ?? "",
        tap: done && task.repeat != nil ? nil : .act(act))
}

/// Open ones first, by their hour.
private func order(_ task: Item) -> (Int, Int64, Int64) {
    (task.doneAt == nil ? 0 : 1, task.dueAt ?? .max, task.createdAt)
}

/// The tasks of today, and the late ones, with those done today.
private func todays(_ input: Input) -> [Item] {
    let today = input.today
    return input.things("task")
        .filter { task in
            if let done = task.doneAt { return input.day(of: done) == today }
            return task.day.map { $0 <= today } ?? false
        }
        .sorted { order($0) < order($1) }
}

func tasks(_ input: Input) -> Glimpse {
    let all = todays(input)
    let count = all.isEmpty ? "" : input.words.app_ofTotal(all.filter { $0.doneAt != nil }.count, all.count)
    return .tasks(
        Glimpse.Tasks(
            title: input.words.app_forToday, count: count, tasks: all.prefix(mostRows).map { mark(input, $0) },
            open: .open("#/"), since: input.since))
}

private func when(_ input: Input, _ entry: DayEntry) -> String {
    let w = input.words
    let time = entry.time.map(clock)
    if entry.day == input.today { return time.map { w.app_todayAt($0) } ?? w.sentence(w.today) }
    if entry.day == Days.adding(1, to: input.today, input.calendar) {
        return time.map { w.app_tomorrowAt($0) } ?? w.sentence(w.tomorrow)
    }
    let day = w.sentence(w.shortDay(entry.day, today: input.today, input.calendar))
    return time.map { w.app_dayAt(day, $0) } ?? day
}

func day(_ input: Input, _ bot: Agent) -> Glimpse {
    let w = input.words
    let entries = input.agenda.lines(from: input.today, input.calendar)
    // What comes next is not what already started today.
    let next = entries.first { entry in entry.day != input.today || entry.time.map { $0 >= input.time } ?? true }
        .map { entry in
            let at = entry.time.map { " " + w.atTime(clock($0)) } ?? ""
            return Glimpse.Next(
                art: looks(of: entry.kind).art, time: when(input, entry), title: entry.title, place: entry.place,
                open: .open("#/"), line: [entry.title + at, entry.place].filter { !$0.isEmpty }.joined(separator: ", "))
        }
    let moments = entries.filter { $0.day == input.today }.prefix(mostRows).map { entry in
        let look = looks(of: entry.kind)
        return Glimpse.Hour(time: entry.time.map(clock) ?? "", art: look.art, color: look.color, title: entry.title)
    }
    return .day(
        Glimpse.Day(
            date: w.longDay(input.today, input.calendar), title: w.app_yourDay, face: input.bot(bot.id),
            moments: Array(moments), tasks: todays(input).prefix(mostRows).map { mark(input, $0) },
            talk: Glimpse.Press(label: w.app_talkWith(bot.name), tap: talk(to: bot.id), strong: true, art: Icons.mic),
            next: next,
            nothing: Glimpse.Note(
                title: w.app_nothingNext, note: w.about(.day), tap: .open("#/"), art: Icons.calendar, color: "red"),
            since: input.since))
}

func habit(_ input: Input) -> Glimpse {
    let w = input.words
    guard let habit = input.things("habit").min(by: { $0.createdAt < $1.createdAt }) else {
        return opening(w.app_noHabit, w.about(.habit), art: Icons.repeat, color: "red")
    }
    let done = habit.doneSince(input.monday(of: input.today))
    let plus =
        habit.marks.contains(input.today)
        ? nil : Tap.act(Act(deed: .done, target: habit.id, kind: habit.kind, version: habit.version))
    return .habit(
        Glimpse.Habit(
            done: done, of: habit.timesAWeek, count: w.app_ofTotal(done, habit.timesAWeek), label: habit.title,
            plus: plus, open: .open("#/"), since: input.since))
}

func medicine(_ input: Input) -> Glimpse {
    let w = input.words
    let all = input.things("medicine").filter { $0.doneAt == nil }
        .flatMap { medicine in medicine.doses(input.today).map { (medicine: medicine, dose: $0) } }
        .sorted { $0.dose.time < $1.dose.time }
    if all.isEmpty { return opening(w.app_noMedicine, w.about(.medicine), art: Icons.pill, color: "red") }
    guard let due = all.first(where: { !$0.dose.taken }) else {
        return opening(w.app_allTaken, w.about(.medicine), art: Icons.check, color: "green")
    }
    let (medicine, dose) = due
    let act = Act(deed: .done, target: medicine.id, kind: medicine.kind, version: medicine.version, at: dose.time)
    let shown = clock(dose.time)
    return .medicine(
        Glimpse.Medicine(
            title: medicine.title, time: dose.time > input.time ? w.app_todayAt(shown) : w.app_nowAt(shown),
            take: Glimpse.Press(label: w.app_took, tap: .act(act), strong: true), open: .open("#/"),
            since: input.since))
}

func parcel(_ input: Input) -> Glimpse {
    let w = input.words
    let coming = input.things("parcel").filter { $0.doneAt == nil }
        .sorted { ($0.day ?? "9999", $0.createdAt) < ($1.day ?? "9999", $1.createdAt) }
    guard let parcel = coming.first(where: { $0.day.map { $0 >= input.today } ?? true }) else {
        return opening(w.app_noParcel, w.about(.parcel), art: Icons.package, color: "orange")
    }
    let headline: String
    if let day = parcel.day {
        headline =
            day == input.today
            ? w.app_arrivesToday
            : day == Days.adding(1, to: input.today, input.calendar)
                ? w.app_arrivesTomorrow : w.app_arrivesOn(w.shortDay(day, today: input.today, input.calendar))
    } else {
        headline = w.app_onTheWay
    }
    let line = [parcel.title, parcel.field("last_state")].filter { !$0.isEmpty }.joined(separator: ", ")
    return .parcel(Glimpse.Parcel(headline: headline, line: line, open: .open("#/"), since: input.since))
}

func bill(_ input: Input, showsMoney: Bool) -> Glimpse {
    let w = input.words
    let due = input.things("bill").filter { $0.doneAt == nil && !input.put(off: $0) }
        .min { ($0.day ?? "9999", $0.createdAt) < ($1.day ?? "9999", $1.createdAt) }
    guard let bill = due else { return opening(w.app_noBill, w.about(.bill), art: Icons.receipt, color: "green") }
    let tomorrow = Days.adding(1, to: input.today, input.calendar)
    let when: String
    if let day = bill.day {
        let said = w.shortDay(day, today: input.today, input.calendar)
        when =
            day == input.today
            ? w.app_dueToday
            : day == tomorrow ? w.app_dueTomorrow : day < input.today ? w.app_overdueSince(said) : w.app_dueOn(said)
    } else {
        when = ""
    }
    let press = { (label: String, deed: Deed, strong: Bool) in
        Glimpse.Press(
            label: label, tap: .act(Act(deed: deed, target: bill.id, kind: bill.kind, version: bill.version)),
            strong: strong)
    }
    return .bill(
        Glimpse.Bill(
            title: bill.title, due: when, amount: (showsMoney ? bill.amount.map { w.money($0) } : nil) ?? "—",
            keys: [press(w.app_later, .later, false), press(w.app_paid, .done, true)], open: .open("#/"),
            since: input.since))
}

private func entries(_ input: Input, _ list: String) -> [Item] {
    input.things("entry").filter { $0.list == list } + input.added(to: list)
}

func menu(_ input: Input) -> Glimpse {
    let w = input.words
    let meals = input.things("meal").filter { $0.doneAt == nil }
    let list = shoppingList(input.things("entry"), w)
    let missing = missingFor(meals, entries(input, list), today: input.today, calendar: input.calendar)
    let lines = missing.joined(separator: "\n")
    let act = Act(deed: .add, target: lines, kind: "entry", title: lines, list: list)
    return .dinner(
        Glimpse.Dinner(
            label: w.app_dinner, title: meals.first { $0.day == input.today }?.title ?? w.app_noMeal,
            missing: missing.isEmpty ? "" : w.app_missing(missing.joined(separator: ", ").lowercased(with: w.locale)),
            add: missing.isEmpty ? nil : Glimpse.Press(label: w.app_addToList, tap: .act(act), strong: true),
            open: .open("#/"), since: input.since))
}

func shopping(_ input: Input) -> Glimpse {
    let w = input.words
    let list = shoppingList(input.things("entry"), w)
    let all = entries(input, list)
        .sorted { ($0.doneAt == nil ? 1 : 0, $0.createdAt) < ($1.doneAt == nil ? 1 : 0, $1.createdAt) }
    let rows = all.prefix(mostRows).map { entry in
        let act = Act(
            deed: entry.doneAt != nil ? .undone : .done, target: entry.id, kind: entry.kind, version: entry.version)
        // One still on its way has nothing to be marked on.
        return Glimpse.Mark(
            title: entry.title, done: entry.doneAt != nil, end: entry.field("quantity"),
            tap: entry.version == 0 ? nil : .act(act))
    }
    let more = input.mainBot.map { talk(to: $0, "lista") } ?? .open("#/novo-bot")
    let line = all.isEmpty ? w.app_emptyList : all.contains { $0.owner == nil } ? w.app_sharedList : ""
    let marked = all.filter { $0.doneAt != nil }.count
    return .shopping(
        Glimpse.Shopping(
            title: list, line: line, count: all.isEmpty ? "" : w.app_ofTotal(marked, all.count), rows: Array(rows),
            more: Glimpse.Press(label: w.app_addMore, tap: more, art: Icons.plus), open: .open("#/"),
            since: input.since))
}
