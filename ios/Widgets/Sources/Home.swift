// The widgets on the home screen, each as its approved drawing.
import AnarchyShared
import SwiftUI
import WidgetKit

struct HomeView: View {
    @Environment(\.widgetFamily) private var family
    let shown: Shown

    private var small: Bool { family == .systemSmall }

    var body: some View {
        content.frame(maxWidth: .infinity, maxHeight: .infinity, alignment: .topLeading)
    }

    @ViewBuilder private var content: some View {
        switch shown.glimpse {
        case .note(let note): noted(note)
        case .ask(let ask): asking(ask)
        case .one(let one): single(one)
        case .team(let team): everyone(team)
        case .said(let said): saying(said)
        case .next(let next): following(next)
        case .day(let day): whole(day)
        case .tasks(let tasks): list(tasks)
        case .habit(let habit): counted(habit)
        case .medicine(let medicine): dose(medicine)
        case .parcel(let parcel): coming(parcel)
        case .bill(let bill): owed(bill)
        case .dinner(let dinner): supper(dinner)
        case .shopping(let shopping): market(shopping)
        case .board(let board): columns(board)
        case .progress(let progress): steps(progress)
        case .money(let money): spent(money)
        case .week(let week): numbers(week)
        }
    }

    private func old(_ since: String?) -> some View {
        Group {
            if let since { Line(text: since, size: Letters.s12, ink: Tint.muted) }
        }
    }

    private func noted(_ note: Glimpse.Note) -> some View {
        VStack(alignment: .leading, spacing: 2) {
            if let art = note.art {
                Icon(art: art, ink: tone(note.color), size: 40).widgetAccentable()
            } else {
                Mark(size: 40)
            }
            Spacer(minLength: 8)
            Line(text: note.title, size: Letters.s15, weight: .semibold, lines: 2)
            Line(text: note.note, ink: Tint.muted, lines: 3)
        }
    }

    private func asking(_ ask: Glimpse.Ask) -> some View {
        Group {
            if small {
                VStack(alignment: .leading) {
                    Portrait(face: ask.face, size: 64)
                    Spacer(minLength: 4)
                    HStack {
                        VStack(alignment: .leading, spacing: 0) {
                            Line(text: shown.words.talk, size: Letters.s15, weight: .semibold)
                            Line(text: shown.words.app_withBot(ask.name), ink: Tint.muted)
                        }
                        Spacer(minLength: 4)
                        Disc(shown: shown, art: Icons.mic, label: shown.words.talk, tap: ask.talk)
                    }
                }
            } else {
                VStack(spacing: 8) {
                    HStack(spacing: 12) {
                        Portrait(face: ask.face, size: 36)
                        Touched(shown: shown, tap: ask.open) {
                            Line(text: ask.line, size: Letters.s15, ink: Tint.muted)
                                .frame(maxWidth: .infinity, alignment: .leading)
                        }
                        Disc(shown: shown, art: Icons.mic, label: shown.words.talk, tap: ask.talk, size: 40)
                    }
                    .padding(.horizontal, 8)
                    .frame(minHeight: 52)
                    .background(Tint.field, in: Capsule())
                    Spacer(minLength: 0)
                    HStack(spacing: 8) {
                        ForEach(ask.shortcuts.indices, id: \.self) { at in
                            let jump = ask.shortcuts[at]
                            Touched(shown: shown, tap: jump.tap) {
                                VStack(spacing: 4) {
                                    Icon(art: jump.art, ink: tone(jump.color), size: 26).widgetAccentable()
                                    Line(text: jump.label, size: Letters.s12, weight: .medium)
                                }
                                .frame(maxWidth: .infinity, minHeight: 62)
                                .background(Tint.field, in: RoundedRectangle(cornerRadius: 16))
                            }
                        }
                    }
                }
            }
        }
    }

    private func single(_ one: Glimpse.One) -> some View {
        VStack(alignment: .leading, spacing: 2) {
            Portrait(face: one.face, size: 64)
            Spacer(minLength: 8)
            Line(text: one.name, size: Letters.s15, weight: .semibold)
            Line(text: one.line, ink: ink(one.tone), lines: 2)
        }
    }

    private func everyone(_ team: Glimpse.Team) -> some View {
        VStack(spacing: 0) {
            HStack {
                Line(text: shown.words.yourBots, size: Letters.s15, weight: .semibold)
                Spacer()
                Line(text: team.waiting, size: Letters.s12, weight: .medium, ink: Tint.orangeInk)
            }
            Spacer(minLength: 8)
            HStack(alignment: .top, spacing: 4) {
                ForEach(team.bots.indices, id: \.self) { at in
                    let bot = team.bots[at]
                    Touched(shown: shown, tap: bot.open) {
                        VStack(spacing: 6) {
                            Portrait(face: bot.face, size: 48)
                            Line(text: bot.name, size: Letters.s12, weight: .medium)
                        }
                        .frame(maxWidth: .infinity)
                    }
                }
            }
        }
    }

    private func saying(_ said: Glimpse.Said) -> some View {
        VStack(alignment: .leading, spacing: 0) {
            Head(title: said.title, line: said.line, lineInk: said.waits ? Tint.orangeInk : Tint.muted) {
                Portrait(face: said.face)
            }
            .privacySensitive()
            old(said.since)
            Spacer(minLength: 8)
            Presses(shown: shown, keys: said.keys)
        }
    }

    private func following(_ next: Glimpse.Next) -> some View {
        VStack(alignment: .leading, spacing: 2) {
            Icon(art: next.art, ink: Tint.red, size: 40).widgetAccentable()
            Spacer(minLength: 8)
            Line(text: next.time, size: Letters.s13, ink: Tint.red)
            Line(text: next.title, size: Letters.s15, weight: .semibold)
            Line(text: next.place, ink: Tint.muted)
        }
    }

    @ViewBuilder private func whole(_ day: Glimpse.Day) -> some View {
        if small {
            if let next = day.next { following(next) } else { noted(day.nothing) }
        } else {
            VStack(alignment: .leading, spacing: 8) {
                HStack(alignment: .top) {
                    VStack(alignment: .leading, spacing: 0) {
                        Line(text: day.date, ink: Tint.muted)
                        Line(text: day.title, size: Letters.s20, weight: .semibold)
                    }
                    Spacer()
                    Portrait(face: day.face, size: 48)
                }
                ForEach(day.moments.prefix(3).indices, id: \.self) { at in
                    let hour = day.moments[at]
                    HStack(spacing: 10) {
                        Line(text: hour.time, ink: Tint.ink).frame(width: 44, alignment: .leading)
                        Icon(art: hour.art, ink: tone(hour.color), size: 20)
                        Line(text: hour.title, size: Letters.s15)
                    }
                }
                Rectangle().fill(Tint.field).frame(height: 1)
                ForEach(day.tasks.prefix(2).indices, id: \.self) { at in
                    MarkRow(shown: shown, mark: day.tasks[at])
                }
                old(day.since)
                Spacer(minLength: 0)
                Presses(shown: shown, keys: [day.talk])
            }
        }
    }

    private func list(_ tasks: Glimpse.Tasks) -> some View {
        VStack(alignment: .leading, spacing: 4) {
            Head(title: tasks.title, end: tasks.count) { Icon(art: Icons.listChecks, ink: Tint.blue, size: 22) }
            ForEach(tasks.tasks.prefix(2).indices, id: \.self) { at in
                MarkRow(shown: shown, mark: tasks.tasks[at])
            }
            old(tasks.since)
        }
    }

    private func counted(_ habit: Glimpse.Habit) -> some View {
        ZStack(alignment: .bottomTrailing) {
            ZStack {
                Circle().stroke(Tint.field, lineWidth: 10)
                Circle()
                    .trim(from: 0, to: habit.of > 0 ? min(1, Double(habit.done) / Double(habit.of)) : 0)
                    .stroke(Tint.blue, style: StrokeStyle(lineWidth: 10, lineCap: .round))
                    .rotationEffect(.degrees(-90))
                    .widgetAccentable()
                VStack(spacing: 0) {
                    Line(text: habit.count, size: Letters.s20, weight: .semibold)
                    Line(text: habit.label, size: Letters.s12, ink: Tint.muted)
                }
                .padding(.horizontal, 12)
            }
            .padding(8)
            .frame(maxWidth: .infinity, maxHeight: .infinity, alignment: .top)
            if let plus = habit.plus {
                Disc(shown: shown, art: Icons.plus, label: habit.label, tap: plus, fill: Tint.blue)
            }
        }
    }

    private func dose(_ medicine: Glimpse.Medicine) -> some View {
        VStack(alignment: .leading, spacing: 0) {
            Head(title: medicine.title, line: medicine.time) { Icon(art: Icons.pill, ink: Tint.red, size: 28) }
                .privacySensitive()
            Spacer(minLength: 8)
            if let take = medicine.take { Presses(shown: shown, keys: [take]) }
        }
    }

    private func coming(_ parcel: Glimpse.Parcel) -> some View {
        VStack(alignment: .leading, spacing: 2) {
            Icon(art: Icons.package, ink: Tint.orange, size: 40).widgetAccentable()
            Spacer(minLength: 8)
            Line(text: parcel.headline, size: Letters.s15, weight: .semibold, lines: 2)
            Line(text: parcel.line, ink: Tint.muted, lines: 2)
        }
    }

    private func owed(_ bill: Glimpse.Bill) -> some View {
        VStack(alignment: .leading, spacing: 0) {
            HStack(spacing: 12) {
                Head(title: bill.title, line: bill.due, lineInk: Tint.orangeInk) {
                    Icon(art: Icons.receipt, ink: Tint.green, size: 40)
                }
                Line(text: bill.amount, size: Letters.s20, weight: .semibold).privacySensitive()
            }
            old(bill.since)
            Spacer(minLength: 8)
            Presses(shown: shown, keys: bill.keys)
        }
    }

    private func supper(_ dinner: Glimpse.Dinner) -> some View {
        VStack(alignment: .leading, spacing: 0) {
            HStack(spacing: 12) {
                Icon(art: Icons.utensils, ink: Tint.pink, size: 40)
                VStack(alignment: .leading, spacing: 0) {
                    Line(text: dinner.label, ink: Tint.muted)
                    Line(text: dinner.title, size: Letters.s15, weight: .semibold, lines: 2)
                }
            }
            old(dinner.since)
            Spacer(minLength: 8)
            HStack {
                Line(text: dinner.missing, ink: Tint.orangeInk, lines: 2)
                Spacer()
                if let add = dinner.add { Presses(shown: shown, keys: [add]).frame(maxWidth: 140) }
            }
        }
    }

    private func market(_ shopping: Glimpse.Shopping) -> some View {
        VStack(alignment: .leading, spacing: 4) {
            Head(title: shopping.title, line: shopping.line, end: shopping.count) {
                Icon(art: Icons.shoppingBasket, ink: Tint.orange, size: 36)
            }
            ForEach(shopping.rows.prefix(5).indices, id: \.self) { at in
                MarkRow(shown: shown, mark: shopping.rows[at])
            }
            old(shopping.since)
            Spacer(minLength: 0)
            Presses(shown: shown, keys: [shopping.more])
        }
    }

    private func columns(_ board: Glimpse.Board) -> some View {
        VStack(alignment: .leading, spacing: 8) {
            Head(title: board.title) { Icon(art: Icons.squareKanban, ink: Tint.violet, size: 32) }
            HStack(spacing: 6) {
                ForEach(board.counts.indices, id: \.self) { at in
                    let count = board.counts[at]
                    let marked = count.marked && count.number > 0
                    VStack(spacing: 0) {
                        Line(
                            text: String(count.number), size: Letters.s20, weight: .semibold,
                            ink: marked ? Tint.orangeInk : Tint.ink)
                        Line(text: count.label, size: Letters.s12, ink: marked ? Tint.orangeInk : Tint.muted)
                    }
                    .frame(maxWidth: .infinity, minHeight: 52)
                    .background(marked ? Tint.orangeSoft : Tint.field, in: RoundedRectangle(cornerRadius: 16))
                }
            }
            ForEach(board.cards.indices, id: \.self) { at in
                let card = board.cards[at]
                Touched(shown: shown, tap: card.open) {
                    Head(title: card.title, line: card.line, lineInk: ink(card.tone)) {
                        Portrait(face: card.face, size: 36)
                    }
                    .padding(.horizontal, 10)
                    .frame(maxWidth: .infinity, minHeight: 52)
                    .background(Tint.field, in: RoundedRectangle(cornerRadius: 18))
                }
                .privacySensitive()
            }
            old(board.since)
        }
    }

    private func steps(_ progress: Glimpse.Progress) -> some View {
        VStack(spacing: 0) {
            HStack {
                Line(text: progress.title, size: Letters.s15, weight: .semibold)
                Spacer()
                Line(text: progress.count, ink: Tint.muted)
            }
            Spacer(minLength: 8)
            HStack(spacing: 2) {
                ForEach(progress.stages.indices, id: \.self) { at in
                    let stage = progress.stages[at]
                    if at > 0 { Icon(art: Icons.chevronRight, ink: Tint.muted, size: 14) }
                    VStack(spacing: 6) {
                        if let face = stage.face {
                            Portrait(face: face, size: 44)
                        } else {
                            Line(text: shown.words.you, size: Letters.s12, weight: .medium)
                                .frame(width: 44, height: 44)
                                .overlay(Circle().strokeBorder(Tint.outline, lineWidth: 2))
                        }
                        Line(text: stage.label, size: Letters.s12, weight: .medium)
                    }
                    .frame(maxWidth: .infinity)
                }
            }
            Spacer(minLength: 0)
        }
        .privacySensitive()
    }

    private func spent(_ money: Glimpse.Money) -> some View {
        VStack(alignment: .leading, spacing: 4) {
            Icon(art: Icons.wallet, ink: Tint.green, size: 40).widgetAccentable()
            Spacer(minLength: 8)
            Line(text: money.amount, size: Letters.s22, weight: .semibold).privacySensitive()
            Line(text: money.note, ink: money.over ? Tint.orangeInk : Tint.muted)
            if let part = money.part { Bar(part: part, color: money.over ? Tint.orange : Tint.green) }
            old(money.since)
        }
        .accessibilityElement(children: .combine)
        .accessibilityLabel("\(money.title), \(money.amount), \(money.note)")
    }

    private func numbers(_ week: Glimpse.Week) -> some View {
        VStack(alignment: .leading, spacing: 14) {
            Head(title: week.title, line: week.line) { Icon(art: Icons.heartPulse, ink: Tint.red, size: 32) }
            ForEach(week.numbers.indices, id: \.self) { at in
                let number = week.numbers[at]
                VStack(spacing: 6) {
                    HStack {
                        Line(text: number.label, size: Letters.s15)
                        Spacer()
                        Line(text: number.value, size: Letters.s15, weight: .semibold).privacySensitive()
                    }
                    Bar(part: number.part, color: tone(number.color))
                }
            }
            old(week.since)
        }
    }
}
