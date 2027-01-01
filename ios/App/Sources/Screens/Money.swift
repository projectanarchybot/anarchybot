// Money on a phone (web/src/things/MoneyPage.svelte): the month, what it went to, what is to pay, the
// subscriptions and the latest spendings.
import AnarchyShared
import SwiftUI
import UIKit

/// A subscription not used for this long is told.
private let unusedMonths = 3
private let billsShown = 2
private let categoriesShown = 4
private let moneyKinds = ["expense", "bill", "subscription"]

struct MoneyScreen: View {
    @Environment(\.words) var words
    @Environment(\.pages) var pages
    let graph: Graph
    let way: Way
    @State var back = 0
    @State var writing: Writing?
    @State var everyBill = false
    @State var everySubscription = false
    @State var copied = false

    private var shown: Date { Calendar.current.date(byAdding: .month, value: -back, to: Date()) ?? Date() }
    private var month: String { String(Days.text(shown).prefix(7)) }

    var body: some View {
        let team = graph.team
        VStack(spacing: 0) {
            Header(title: words.apps["dinheiro"] ?? "") {
                if !team.watches {
                    AddButton(label: pages.things_kinds_add["expense"] ?? "") { add() }
                        .accessibilityIdentifier("addMoney")
                }
            }
            Listing(graph: graph, spacing: 20) { content }
        }
        .task(id: "\(team.workspace?.itemsRev ?? 0) \(month)") {
            let asked = month
            graph.tell {
                $0.read(Questions.money(asked))
                $0.read(Questions.waiting("bill"))
                $0.read(Questions.waiting("subscription"))
            }
        }
        .sheet(item: $writing) { ThingForm(graph: graph, writing: $0) }
        .privacySensitive()
    }

    private func add(_ kind: String = "expense", _ start: Begun = Begun()) {
        writing = Writing(kinds: kind == "expense" ? moneyKinds : [kind], start: start)
    }

    private func change(_ item: Item) {
        if !graph.team.watches { writing = Writing(kinds: [item.kind], item: item) }
    }

    private func said(_ cents: Int64, _ currency: String) -> String {
        words.price(Amount(cents: cents, currency: currency))
    }

    private func waiting(_ kind: String) -> [Item] {
        graph.team.things([Questions.waiting(kind)]).filter { $0.kind == kind && $0.doneAt == nil }
    }

    @ViewBuilder
    private var content: some View {
        let team = graph.team
        let money = team.answer(Questions.money(month))
        let toPay = waiting("bill")
        let subscribed = waiting("subscription")
        let months = money?.months ?? []
        if let money {
            summary(money.months)
        }
        if money != nil && toPay.isEmpty && subscribed.isEmpty && months.isEmpty && !team.watches {
            let names = pages.things_moneyExamples_name
            Heading(pages.things_examplesTitle)
            Examples(
                examples: names.indices.map {
                    Example(
                        id: names[$0], name: names[$0], detail: pages.things_moneyExamples_detail[$0], color: "green")
                }
            ) { name in
                if let at = names.firstIndex(of: name) {
                    add(pages.things_moneyExamples_kind[at], Begun(title: name))
                }
            }
        }
        if !toPay.isEmpty { bills(toPay) }
        if !months.isEmpty { categories(months) }
        if !subscribed.isEmpty { subscriptions(subscribed, money?.subscriptions ?? []) }
        if let last = money?.last, !last.isEmpty {
            VStack(alignment: .leading, spacing: 4) {
                Title(pages.things_latest, size: Letters.s16)
                ForEach(last) { spent in
                    line(spent, under: added(spent))
                }
            }
        }
    }

    private func summary(_ months: [MoneyMonth]) -> some View {
        let main = months.first
        let title = words.monthName(shown)
        return HStack(alignment: .bottom) {
            VStack(alignment: .leading, spacing: 2) {
                Note(words.sentence(title))
                Text(said(main?.total ?? 0, main?.currency ?? homeCurrency(words.language)))
                    .letters(Letters.s34, .semibold)
                if let main, main.before != 0 {
                    // A round difference is said without cents.
                    let difference = said(abs(main.total - main.before), main.currency)
                        .replacingOccurrences(of: "[.,]00(?!\\d)", with: "", options: .regularExpression)
                    let earlier = Calendar.current.date(byAdding: .month, value: -1, to: shown) ?? shown
                    let previous = words.monthName(earlier)
                    let less = main.total <= main.before
                    Text(less ? pages.things_less(difference, previous) : pages.things_more(difference, previous))
                        .letters(Letters.s15, .medium)
                        .foregroundStyle(less ? Tint.greenInk : Tint.orangeInk)
                }
                ForEach(months.dropFirst(), id: \.currency) {
                    Text(said($0.total, $0.currency)).letters(Letters.s15, .semibold)
                }
            }
            .frame(maxWidth: .infinity, alignment: .leading)
            IconButton(art: Icons.chevronLeft, label: pages.things_previousMonth, size: 44) { back += 1 }
            IconButton(art: Icons.chevronRight, label: pages.things_nextMonth, size: 44) { back -= 1 }
                .disabled(back == 0)
                .opacity(back == 0 ? 0.4 : 1)
        }
    }

    private func bills(_ toPay: [Item]) -> some View {
        VStack(alignment: .leading, spacing: 8) {
            Heading(pages.things_toPay)
            Card {
                ForEach(everyBill ? toPay : Array(toPay.prefix(billsShown))) { bill in
                    HStack(spacing: 12) {
                        Button {
                            change(bill)
                        } label: {
                            VStack(alignment: .leading, spacing: 2) {
                                Text(bill.title).letters(Letters.s15, .semibold).lineLimit(2)
                                if let due = due(bill) {
                                    Note(due.said, ink: due.late ? Tint.orangeInk : Tint.muted)
                                }
                            }
                            .frame(maxWidth: .infinity, minHeight: 44, alignment: .leading)
                            .contentShape(Rectangle())
                        }
                        .buttonStyle(.plain)
                        if let amount = bill.amount { Text(words.price(amount)).letters(Letters.s15, .medium) }
                        let code = bill.field("pay_code")
                        if !code.isEmpty {
                            IconButton(
                                art: Icons.copy, label: pages.things_copyCode(bill.title), size: 44, fill: Tint.field
                            ) {
                                UIPasteboard.general.string = code
                                copied = true
                                AccessibilityNotification.Announcement(words.copied).post()
                            }
                        }
                    }
                }
            }
            if toPay.count > billsShown && !everyBill {
                PillButton(text: pages.things_seeAll(toPay.count), fill: .quiet, height: 44) { everyBill = true }
            }
            let helper = graph.team.bots.first
            Note(copied ? words.copied : helper.map { pages.things_neverPays($0.name) } ?? pages.things_youPay)
        }
    }

    private func categories(_ months: [MoneyMonth]) -> some View {
        VStack(alignment: .leading, spacing: 8) {
            Heading(pages.things_whereTo)
            Card {
                ForEach(months, id: \.currency) { one in
                    let amounts = one.categories.map(pair)
                    let most = max(amounts.map(\.cents).max() ?? 1, 1)
                    ForEach(amounts.prefix(categoriesShown), id: \.category) { category, cents in
                        bar(category, cents, most, one.currency)
                    }
                }
            }
        }
    }

    private func pair(_ values: [Value]) -> (category: String, cents: Int64) {
        var cents: Int64 = 0
        if values.count > 1, case .number(let number) = values[1] { cents = number }
        return (values.first?.string ?? "", cents)
    }

    private func bar(_ written: String, _ cents: Int64, _ most: Int64, _ currency: String) -> some View {
        let key = categoryOf(written)
        let look = categoryLooks.first { $0.key == key }
        let name = key.flatMap { pages.things_categories[$0] } ?? (written.isEmpty ? pages.things_noCategory : written)
        let fill = look.map { $0.tone == "field" ? Tint.muted : tone($0.tone) } ?? Tint.muted
        return VStack(spacing: 6) {
            HStack(spacing: 8) {
                Text(name).letters(Letters.s15, .medium).lineLimit(1).frame(maxWidth: .infinity, alignment: .leading)
                Text(said(cents, currency)).letters(Letters.s15, .medium)
            }
            Capsule()
                .fill(Tint.line)
                .frame(height: 6)
                .overlay(alignment: .leading) {
                    GeometryReader { box in
                        Capsule().fill(fill).frame(width: box.size.width * Double(cents) / Double(most))
                    }
                }
                .accessibilityHidden(true)
        }
        .accessibilityElement(children: .combine)
    }

    private func subscriptions(_ subscribed: [Item], _ pays: [Subscriptions]) -> some View {
        let limit = Days.text(Calendar.current.date(byAdding: .month, value: -unusedMonths, to: Date()) ?? Date())
        let unused = subscribed.filter { !$0.field("used").isEmpty && $0.field("used") < limit }
        let sentence = pages.things_youPayMonthly(pays.map { said($0.monthly, $0.currency) })
        return Card {
            Title(pages.things_subscriptions, size: Letters.s16)
            Text(unused.isEmpty ? sentence : "\(sentence) \(pages.things_unused(unused.count))").letters()
            ForEach(everySubscription ? subscribed : unused) { one in
                let idle = unused.contains { $0.id == one.id }
                let since = idle ? Days.date(one.field("used")) : nil
                line(one, under: since.map { pages.things_unusedSince(words.monthName($0)) } ?? "")
                if !graph.team.watches && idle {
                    PillButton(text: words.cancel, height: 44) {
                        way.ask(graph.team, pages.things_cancelRequest(one.title, one.field("how_to_cancel")))
                    }
                    .accessibilityLabel(pages.things_cancelNamed(one.title))
                }
            }
            if subscribed.count > unused.count {
                PillButton(
                    text: everySubscription ? pages.things_seeFewer : pages.things_seeAll(subscribed.count),
                    fill: .quiet, height: 44
                ) { everySubscription.toggle() }
            }
        }
    }

    /// A thing with what it costs, and what is said under its name.
    private func line(_ item: Item, under: String) -> some View {
        Button {
            change(item)
        } label: {
            HStack(spacing: 12) {
                VStack(alignment: .leading, spacing: 2) {
                    Text(item.title).letters(Letters.s15, .semibold).lineLimit(2)
                    if !under.isEmpty { Note(under) }
                }
                .frame(maxWidth: .infinity, alignment: .leading)
                if let amount = item.amount { Text(words.price(amount)).letters(Letters.s15, .medium) }
            }
            .frame(minHeight: 52)
            .contentShape(Rectangle())
        }
        .buttonStyle(.plain)
    }

    /// When a bill is due, and whether that is now or gone by.
    private func due(_ bill: Item) -> (said: String, late: Bool)? {
        guard let day = bill.day, let date = Days.date(day) else { return nil }
        let today = Days.text(Date())
        if day == today { return (pages.things_dueToday, true) }
        if day < today { return (pages.things_overdue(words.shortDay(date)), true) }
        return (dayLabel(words, pages, day, today: today), false)
    }

    /// When and how a spending was noted, and by whom when not by the person.
    private func added(_ spent: Item) -> String {
        let team = graph.team
        let today = Days.text(Date())
        let how: String? =
            switch spent.field("from") {
            case "photo": pages.things_fromPhoto
            case "voice": pages.things_fromVoice
            case "notice": pages.things_fromNotice
            default: nil
            }
        let by = spent.madeBy ?? ""
        let others = by.isEmpty || by == team.me || by == team.myName ? nil : pages.things_by(by)
        return [dayLabel(words, pages, spent.day ?? today, today: today), how, others]
            .compactMap(\.self).joined(separator: ", ")
    }
}
