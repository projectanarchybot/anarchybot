// The limits of the accounts, as the screen of the web on a phone (web/src/limits). They are asked when the
// screen opens and on the button, never by a loop.
import AnarchyShared
import SwiftUI

struct LimitsScreen: View {
    @Environment(\.words) var words
    @Environment(\.pages) var pages
    let graph: Graph
    @State var failed = ""

    var body: some View {
        let accounts = graph.team.answer(Questions.accountLimits)
        VStack(spacing: 0) {
            Header(title: pages.limits_title) {
                IconButton(art: Icons.refresh, label: pages.limits_refresh, size: 44, action: ask)
                    .accessibilityIdentifier("refreshLimits")
            }
            Listing(graph: graph, failed: failed) {
                if let accounts {
                    ForEach(accounts) { account in
                        LimitedAccount(account: account) { use(account.id) }
                    }
                    Note(pages.limits_legend)
                } else {
                    Note(pages.limits_loading)
                }
            }
        }
        .task(id: graph.team.link == .online) { ask() }
    }

    private func ask() {
        graph.tell { $0.read(Questions.accountLimits) }
    }

    /// Nothing changes account by itself: only this touch.
    private func use(_ id: String) {
        guard let session = graph.session else { return }
        failed = ""
        Task {
            let reason = await session.refusal(.useAccount(id))
            failed = words.refused(reason)
            ask()
        }
    }
}

private struct LimitedAccount: View {
    @Environment(\.words) var words
    @Environment(\.pages) var pages
    let account: AccountLimit
    let use: () -> Void

    private var title: String {
        guard let engine = account.engine else { return account.name }
        let own =
            account.included
            ? pages.accounts_included : account.name.isEmpty ? pages.accounts_mainName : account.name
        return "\(engineNames[engine] ?? engine), \(own)"
    }

    /// Charged by use: a key, of its own or of a service.
    private var paid: Bool { account.engine == nil || account.keyEnd != nil || account.spentUsd != nil }

    private var under: String {
        if account.included { return pages.accounts_includedNote }
        if let end = account.keyEnd { return pages.services_keyEnding(end) }
        if paid { return pages.accounts_noKey }
        if account.state == "signedOut" { return pages.accounts_noLogin }
        return account.plan.map { pages.limits_plan($0) } ?? pages.limits_noPlan
    }

    var body: some View {
        Card {
            HStack(spacing: 12) {
                BrandMark(brand: account.brand, size: 40) { Tile(art: Icons.key, tone: "violet", size: 40) }
                VStack(alignment: .leading, spacing: 2) {
                    Text(title).letters(Letters.s15, .semibold).lineLimit(2)
                    Note(under)
                }
                .frame(maxWidth: .infinity, alignment: .leading)
            }
            .accessibilityElement(children: .combine)
            state
            if account.stale {
                let seen = account.windows.map(\.seenAt).max() ?? 0
                Note(
                    seen == 0
                        ? pages.limits_noAnswer
                        : pages.limits_noAnswerSince(words.comingIn(seen, locale: words.locale)))
            }
            if paid { spentByUse }
            ForEach(Array(account.windows.enumerated()), id: \.offset) { WindowRow(window: $0.element) }
            if account.windows.isEmpty && !paid {
                Note(account.state == "signedOut" ? pages.limits_signInToSee : pages.limits_nothingKnown)
            }
        }
    }

    @ViewBuilder
    private var state: some View {
        if account.state == "limited" {
            Tag(
                account.until.map { words.pill_backAt(words.comingIn($0, locale: words.locale)) }
                    ?? pages.limits_atLimit,
                ink: Tint.redInk)
        } else if account.inUse {
            Tag(pages.accounts_inUse, ink: Tint.greenInk)
        } else if account.state == "signedOut" {
            Tag(pages.accounts_noLogin)
        } else if account.engine != nil {
            PillButton(text: pages.limits_useThis, wide: true, action: use)
                .accessibilityLabel("\(pages.limits_useThis): \(title)")
        }
    }

    @ViewBuilder
    private var spentByUse: some View {
        if let spent = account.spentUsd {
            Title(
                pages.amount(spent, estimated: account.estimated, locale: words.locale.identifier),
                size: Letters.s28)
            Text(pages.limits_inMonth(month)).letters().foregroundStyle(Tint.muted)
        } else {
            Text(pages.limits_spentUnknown).letters(Letters.s15, .medium)
        }
        Note(pages.limits_byUse)
    }

    private var month: String {
        words.monthTitle(Date()).lowercased(with: words.locale)
    }
}

private struct WindowRow: View {
    @Environment(\.words) var words
    @Environment(\.pages) var pages
    let window: LimitWindow

    var body: some View {
        let length = window.minutes.map { pages.limits_length($0) }
        let title = [window.name, length].compactMap(\.self).joined(separator: ", ")
        let left = leftOf(window)
        let tone = toneOf(window)
        let bar = tone == "red" ? Tint.red : tone == "orange" ? Tint.orange : Tint.green
        let ink = tone == "red" ? Tint.redInk : tone == "orange" ? Tint.orangeInk : Tint.ink
        VStack(alignment: .leading, spacing: 6) {
            HStack(spacing: 12) {
                Text(title.isEmpty ? pages.limits_window : title)
                    .letters(Letters.s15, .medium)
                    .frame(maxWidth: .infinity, alignment: .leading)
                Text(left.map { pages.limits_left(String($0)) } ?? pages.limits_unknown)
                    .letters(Letters.s15, .semibold)
                    .foregroundStyle(ink)
            }
            Meter(part: Double(left ?? 0) / 100, tone: bar)
                .overlay { mark }
            Note(renews)
            if let warning { Note(warning, ink: ink) }
        }
        .accessibilityElement(children: .combine)
    }

    /// Where the time of the window is, over the bar of what is left of it.
    @ViewBuilder
    private var mark: some View {
        if let part = timeLeft(window, now: now()) {
            GeometryReader { room in
                Capsule()
                    .fill(Tint.ink)
                    .frame(width: 3, height: 16)
                    .offset(x: min(room.size.width * part, room.size.width - 3), y: (room.size.height - 16) / 2)
            }
            .accessibilityHidden(true)
        }
    }

    private var renews: String {
        if let resets = window.resetsAt {
            return pages.limits_renews("\(dayAhead(resets)), \(Days.time(at: resets))")
        }
        // A window that has not started counting says so by having nothing used.
        return window.usedPercent == 0 ? pages.limits_renewsOnUse : pages.limits_renewsUnknown
    }

    private var warning: String? {
        if leftOf(window) == 0 { return pages.limits_reached }
        return window.runsOutAt.map { pages.limits_runsOut(dayAhead($0)) }
    }

    /// A day to come, as told in passing: "today", "tomorrow", a day of this week, or a date.
    private func dayAhead(_ at: Int64) -> String {
        let date = Date(timeIntervalSince1970: Double(at) / 1000)
        switch daysBetween(Days.text(Date()), Days.text(date)) {
        case ...0: return words.today
        case 1: return words.tomorrow
        case 2..<7: return words.weekday(date).lowercased(with: words.locale)
        default: return words.shortDay(date)
        }
    }
}
