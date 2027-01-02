// The profile: who the person is, the numbers of their year and what is of their account
// (web/src/settings/sections/Perfil.svelte and ProfileYear.svelte).
import AnarchyShared
import SwiftUI

extension Graph {
    /// The name the person is shown by: the one of their account here, what the bots call them, or "owner".
    func shownName(_ owner: String) -> String {
        let name = team.workspace?.people.first { $0.id == team.me }?.name ?? ""
        return !name.isEmpty ? name : !team.myName.isEmpty ? team.myName : owner
    }
}

struct ProfilePart: View {
    @Environment(\.dynamicTypeSize) var letters
    @Environment(\.words) var words
    @Environment(\.pages) var pages
    @Environment(\.openURL) var open
    let graph: Graph

    var body: some View {
        who
        FromServer(
            graph: graph, answers: MyYear.self, command: .myYear(offset: TimeZone.current.secondsFromGMT() / 60),
            field: "myYear"
        ) { year, _ in YearNumbers(graph: graph, year: year) }
        if graph.team.who.participates { AwayCard(graph: graph) }
        WebCards(graph: graph, section: .perfil, who: graph.team.who)
        if !graph.team.owns { AccountCard(graph: graph) }
        // The store asks for it inside the app too.
        PillButton(text: pages.account_privacy, wide: true) {
            if let url = URL(string: pages.account_privacyPage) { open(url) }
        }
        .accessibilityIdentifier("privacy")
    }

    private var who: some View {
        let called = graph.team.myName
        let shown = graph.shownName(words.owner)
        let layout =
            letters.isAccessibilitySize
            ? AnyLayout(VStackLayout(alignment: .leading, spacing: 10)) : AnyLayout(HStackLayout(spacing: 12))
        return layout {
            Initial(name: shown, size: 48)
            VStack(alignment: .leading, spacing: 2) {
                Text(shown).letters(Letters.s18, .semibold)
                Note(pages.youCard_forBots(called.isEmpty ? shown : called))
            }
            .frame(maxWidth: .infinity, alignment: .leading)
            .accessibilityElement(children: .combine)
            PillButton(text: pages.youCard_edit, height: 44) {
                if let url = graph.web(webSettings(SettingsSection.perfil.rawValue)) { open(url) }
            }
            .accessibilityHint(words.app_opensBrowser)
            .accessibilityIdentifier("editProfile")
        }
    }
}

private struct YearNumbers: View {
    @Environment(\.pages) var pages
    let graph: Graph
    let year: MyYear

    private var locale: Locale { Locale(identifier: graph.choices.language) }
    private var total: Int { year.days.reduce(0, +) }
    private var active: Int { year.days.filter { $0 > 0 }.count }

    /// The bots asked that are still there.
    private var bots: [(bot: Agent, share: YearShare)] {
        shares(year.bots).compactMap { one in
            graph.team.workspace?.agents.first { $0.id == one.bot.agentId }.map { (bot: $0, share: one) }
        }
    }

    var body: some View {
        if !year.ever {
            Card { Text(pages.profileYear_never).letters().foregroundStyle(Tint.muted) }
        } else {
            // Side by side, or one under the other when the letters are large.
            ViewThatFits(in: .horizontal) {
                // The three as tall as the tallest.
                HStack(alignment: .top, spacing: 8) { numbers }.fixedSize(horizontal: false, vertical: true)
                VStack(spacing: 8) { numbers }
            }
            if total == 0 {
                Card { Text(pages.profileYear_newYear(String(year.year))).letters().foregroundStyle(Tint.muted) }
            } else {
                activity
                highlights
                if !bots.isEmpty { perBot }
            }
        }
    }

    @ViewBuilder
    private var numbers: some View {
        let today = Calendar.current.ordinality(of: .day, in: .year, for: Date()) ?? 1
        let askedToday = year.days.indices.contains(today - 1) && year.days[today - 1] > 0
        number(pages.profileYear_requests, total, pages.profileYear_thisYear)
        number(pages.profileYear_activeDays, active, pages.profileYear_thisYear)
        number(
            pages.profileYear_inARow, year.streak,
            askedToday ? pages.profileYear_includingToday : pages.profileYear_untilYesterday)
    }

    private func number(_ name: String, _ value: Int, _ note: String) -> some View {
        Card(radius: 18, spacing: 2) {
            Note(name)
            Text(value.formatted(.number.locale(locale))).letters(Letters.s22, .semibold)
            Note(note)
            Spacer(minLength: 0)
        }
        .accessibilityElement(children: .combine)
    }

    private var activity: some View {
        let columns = yearColumns(year: year.year, days: year.days)
        return Card {
            Title(pages.profileYear_activity, size: Letters.s16)
            // One thing to who listens: the names of the months say nothing away from the squares.
            VStack(alignment: .leading, spacing: 12) {
                Canvas { context, size in
                    let step = size.width / Double(columns.count)
                    for (x, column) in columns.enumerated() {
                        for (y, level) in column.enumerated() {
                            guard let level else { continue }
                            let square = CGRect(
                                x: Double(x) * step, y: Double(y) * step, width: step * 0.77, height: step * 0.77)
                            let fill = level == 0 ? Tint.field : Tint.blue.opacity([0.35, 0.65, 1][level - 1])
                            context.fill(Path(roundedRect: square, cornerRadius: step * 0.15), with: .color(fill))
                        }
                    }
                }
                .aspectRatio(Double(columns.count) / 7, contentMode: .fit)
                HStack {
                    ForEach([0, 2, 4, 6, 8, 10, 11], id: \.self) { month in
                        Text(symbols.shortStandaloneMonthSymbols[month])
                            .letters(Letters.s12)
                            .foregroundStyle(Tint.muted)
                        if month != 11 { Spacer(minLength: 0) }
                    }
                }
                // The squares do not grow with the letters, and the months have to stay under their columns.
                .dynamicTypeSize(...DynamicTypeSize.large)
            }
            .accessibilityElement(children: .ignore)
            .accessibilityLabel(pages.profileYear_activeIn(active, String(year.year)))
        }
    }

    private var symbols: DateFormatter {
        let formatter = DateFormatter()
        formatter.locale = locale
        return formatter
    }

    private var highlights: some View {
        let sums = byWeekday(year: year.year, days: year.days)
        let busiest = sums.firstIndex(of: sums.max() ?? 0) ?? 0
        let top = bots.max { $0.share.bot.requests < $1.share.bot.requests }
        return Card {
            Title(pages.profileYear_highlights, size: Letters.s16)
            if let top { highlight(pages.profileYear_topBot, top.bot.name) }
            highlight(pages.profileYear_busiestDay, symbols.standaloneWeekdaySymbols[busiest])
            if let top, let provider = engineNames[top.bot.engine] {
                highlight(pages.profileYear_provider, provider)
            }
        }
    }

    private func highlight(_ name: String, _ value: String) -> some View {
        HStack(spacing: 8) {
            Text(name).letters().foregroundStyle(Tint.muted).frame(maxWidth: .infinity, alignment: .leading)
            Text(value).letters(Letters.s15, .medium).multilineTextAlignment(.trailing)
        }
        .accessibilityElement(children: .combine)
    }

    private var perBot: some View {
        Card {
            Title(pages.profileYear_perBot, size: Letters.s16)
            ForEach(Array(bots.prefix(5)), id: \.bot.id) { one in
                HStack(spacing: 10) {
                    BotFace(shape: one.bot.shape, tone: tone(one.bot.color), size: 24)
                    Text(one.bot.name).letters(Letters.s15, .medium).lineLimit(1)
                        .frame(maxWidth: .infinity, alignment: .leading)
                    Capsule().fill(Tint.field)
                        .overlay(alignment: .leading) {
                            Capsule().fill(tone(one.bot.color)).frame(width: 96 * Double(one.share.share) / 100)
                        }
                        .frame(width: 96, height: 8)
                        .accessibilityHidden(true)
                    Text("\(one.share.share)%").letters(Letters.s13).foregroundStyle(Tint.muted)
                }
                .frame(minHeight: 36)
                .accessibilityElement(children: .combine)
            }
        }
    }
}
