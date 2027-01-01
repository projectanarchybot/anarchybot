// What a month consumed, as the web says it on a phone (web/src/usage): the total, day by day, which bot
// consumed it and what kind of asking it went to.
import AnarchyShared
import SwiftUI

/// How far back the month can be chosen.
private let listedMonths = 12

struct UsageScreen: View {
    @Environment(\.words) var words
    @Environment(\.pages) var pages
    let graph: Graph
    let way: Way
    @State var back = 0

    private var month: String { Days.firstOfMonth(months: -back) }
    /// `YYYY-MM`, as the server names a month.
    private var key: String { String(month.prefix(7)) }

    private var question: Question<MonthUsage> {
        let middle = Days.date(Days.adding(14, to: month)) ?? Date()
        return Questions.usage(key, offset: TimeZone.current.secondsFromGMT(for: middle) / 60)
    }

    var body: some View {
        let team = graph.team
        let usage = team.answer(question)
        VStack(spacing: 0) {
            Header(title: words.apps["uso"] ?? "")
            Listing(graph: graph, spacing: 12) {
                Pick(
                    name: pages.usagePage_month,
                    options: (0..<listedMonths).map { (value: String($0), text: title(monthsBack: $0)) },
                    chosen: String(back)
                ) { back = Int($0) ?? 0 }
                if team.owns {
                    PillButton(text: pages.limits_title, wide: true) { way.go(.page("limites")) }
                        .accessibilityIdentifier("limits")
                }
                if let usage {
                    SpentCard(usage: usage, month: month, current: back == 0).id(key)
                    byBot(usage)
                    if !usage.sources.isEmpty { sources(usage) }
                } else {
                    Note(pages.usagePage_loading)
                }
            }
        }
        // Asked again when the month changes and when something more was consumed.
        .task(id: "\(key) \(team.workspace?.spend?.usedUsd ?? 0)") {
            let question = question
            graph.tell { $0.read(question) }
        }
    }

    private func title(monthsBack: Int) -> String {
        guard let date = Days.date(Days.firstOfMonth(months: -monthsBack)) else { return "" }
        return words.monthTitle(date)
    }

    private func byBot(_ usage: MonthUsage) -> some View {
        let lines = spentBy(usage.agents) { id in
            let bot = graph.team.agent(id)
            return bot.removed || bot.name.isEmpty
        }
        return Card {
            if lines.isEmpty { Text(pages.usagePage_nothing).letters().foregroundStyle(Tint.muted) }
            ForEach(lines, id: \.agentId) { line in
                HStack(spacing: 12) {
                    if !line.agentId.isEmpty {
                        let bot = graph.team.agent(line.agentId)
                        BotFace(shape: bot.shape, tone: tone(bot.color), size: 36)
                    }
                    VStack(alignment: .leading, spacing: 2) {
                        Text(line.agentId.isEmpty ? pages.usagePage_removed : graph.team.agent(line.agentId).name)
                            .letters()
                            .lineLimit(1)
                        Note(detail(line))
                    }
                    .frame(maxWidth: .infinity, alignment: .leading)
                    Text(spent(line)).letters(Letters.s15, .semibold).multilineTextAlignment(.trailing)
                }
                .accessibilityElement(children: .combine)
            }
        }
    }

    private func detail(_ line: AgentUsage) -> String {
        let answers = pages.usagePage_answerCount(line.turns)
        guard let limit = line.limitUsd, limit > 0 else { return answers }
        return "\(answers), \(pages.usagePage_shareOfLimit(String(Int((line.spentUsd / limit * 100).rounded()))))"
    }

    private func spent(_ line: AgentUsage) -> String {
        let amount = pages.amount(line.spentUsd, estimated: line.estimated, locale: words.locale.identifier)
        if !line.unpriced { return amount }
        return line.spentUsd == 0 ? pages.usagePage_unknownCost : "\(amount), \(pages.usagePage_partUnknown)"
    }

    private func sources(_ usage: MonthUsage) -> some View {
        Card {
            Title(pages.usagePage_sources, size: Letters.s16)
            ForEach(usage.sources, id: \.source) { one in
                let said = source(one.source)
                HStack(spacing: 12) {
                    VStack(alignment: .leading, spacing: 2) {
                        Text(said.title).letters(Letters.s15, .semibold)
                        Note(said.note)
                    }
                    .frame(maxWidth: .infinity, alignment: .leading)
                    Text(pages.amount(one.spentUsd, estimated: one.estimated, locale: words.locale.identifier))
                        .letters(Letters.s15, .semibold)
                }
                .accessibilityElement(children: .combine)
                Meter(part: usage.spentUsd > 0 ? one.spentUsd / usage.spentUsd : 0, tone: said.tone)
            }
        }
    }

    private func source(_ name: String) -> (title: String, note: String, tone: Color) {
        switch name {
        case "conversation":
            (pages.usagePage_source_conversation_title, pages.usagePage_source_conversation_note, Tint.blue)
        case "unattended":
            (pages.usagePage_source_unattended_title, pages.usagePage_source_unattended_note, Tint.orange)
        default: (pages.usagePage_source_team_title, pages.usagePage_source_team_note, Tint.violet)
        }
    }
}

extension PageWords {
    /// An amount of a month, told as worked out when part of it was.
    func amount(_ value: Double, estimated worked: Bool, locale: String) -> String {
        let said = dollars(value, locale: locale)
        return worked ? estimated(said) : said
    }
}

/// A part of the whole in bars; what it shows is written beside it.
struct Meter: View {
    let part: Double
    let tone: Color

    var body: some View {
        Segments(done: Int((min(1, max(0, part)) * 40).rounded()), total: 40, tone: tone)
    }
}

private struct SpentCard: View {
    @Environment(\.words) var words
    @Environment(\.pages) var pages
    let usage: MonthUsage
    /// Its first day.
    let month: String
    let current: Bool
    @State var chosen: Int?

    var body: some View {
        let today = current ? Days.calendar().component(.day, from: Date()) : nil
        let ahead = today.flatMap { forecast(spent: usage.spentUsd, today: $0, length: usage.days.count) }
        let language = words.locale.identifier
        return Card {
            Note(pages.usagePage_spent)
            Title(amount(usage.spentUsd), size: Letters.s34)
            if let limit = usage.limitUsd { Note(pages.outOf(dollars(limit, locale: language))) }
            if !usage.days.isEmpty {
                let at = min(max(chosen ?? ((today ?? usage.days.count) - 1), 0), usage.days.count - 1)
                let told = told(at, today: today)
                DayBars(label: pages.usagePage_byDay, days: usage.days, at: at, told: told) { chosen = $0 }
                Note(chosen == nil ? ahead.map { pages.usagePage_pace(amount($0)) } ?? told : told)
            }
        }
    }

    private func amount(_ value: Double) -> String {
        pages.amount(value, estimated: usage.estimated, locale: words.locale.identifier)
    }

    private func told(_ at: Int, today: Int?) -> String {
        if at + 1 == today { return pages.usagePage_today(String(at + 1), amount(usage.days[at])) }
        let date = Days.date(Days.adding(at, to: month)) ?? Date()
        return pages.usagePage_on(words.shortDay(date), amount(usage.days[at]))
    }
}

/// A bar for each day, one control for the whole month: a touch or the reader goes from day to day.
private struct DayBars: View {
    let label: String
    let days: [Double]
    let at: Int
    let told: String
    let choose: (Int) -> Void
    @State var width = 1.0

    var body: some View {
        let most = days.max() ?? 0
        HStack(alignment: .bottom, spacing: 2) {
            ForEach(days.indices, id: \.self) { day in
                let value = days[day]
                RoundedRectangle(cornerRadius: 3)
                    .fill(value == 0 ? Tint.line : day == at ? Tint.blue : Tint.blue.opacity(0.56))
                    .frame(maxWidth: .infinity)
                    .frame(height: value == 0 ? 2 : max(4, value / most * 96))
            }
        }
        .frame(height: 96, alignment: .bottom)
        .contentShape(Rectangle())
        .onGeometryChange(for: Double.self, of: { $0.size.width }) { width = $0 }
        .onTapGesture { place in
            choose(min(max(Int(place.x / width * Double(days.count)), 0), days.count - 1))
        }
        .accessibilityElement(children: .ignore)
        .accessibilityLabel(label)
        .accessibilityValue(told)
        .accessibilityAdjustableAction { direction in
            choose(min(max(at + (direction == .increment ? 1 : -1), 0), days.count - 1))
        }
    }
}
