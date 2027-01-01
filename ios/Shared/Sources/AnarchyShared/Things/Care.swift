// What the screens of the server and of the providers of AI make of what they were told, as
// android/app/.../screens/ServerCare.kt and Accounts.kt.
import Foundation

/// The programs that run the models, by the names people know them by.
public let toolNames = ["claude": "Claude Code", "codex": "Codex"]

/// The button at the end of the row of an account, or what is said there instead.
public enum AccountDeed: Equatable, Sendable {
    case retry, stop, repair, install, enter, noLogin, noKey, inUse, ready
}

/// `signsIn` is false where only API keys are taken. `installing` is the one of this account, and only of the
/// chosen one.
public func deed(
    of account: ProviderAccount, _ program: ServerEngine?, _ installing: Installation?, signsIn: Bool
) -> AccountDeed {
    let installed = program?.installed == true
    if let installing { return installing.failed != nil ? .retry : .stop }
    if signsIn && account.chosen && program?.broken == true { return .repair }
    if signsIn && account.chosen && account.account == nil && !installed { return .install }
    if account.account == nil && account.command != nil && installed { return .enter }
    if account.account == nil { return signsIn ? .noLogin : .noKey }
    return account.chosen ? .inUse : .ready
}

/// The line under the name of an account.
public func detail(
    of account: ProviderAccount, _ program: ServerEngine?, _ installing: Installation?, signsIn: Bool,
    _ pages: any PageWords
) -> String {
    if let installing {
        if let failed = installing.failed { return pages.otherTools_failed[failed] ?? "" }
        return switch installing.step {
        case "download": pages.accounts_downloading(installing.percent)
        case "wait": pages.accounts_waitingBots
        default: pages.accounts_checking
        }
    }
    if account.account == "included" { return pages.accounts_includedNote }
    if account.account == "key" { return pages.services_keyEnding(account.keyEnd ?? "") }
    if signsIn && account.chosen && program?.broken == true { return pages.accounts_broken }
    if account.account == "login" { return pages.accounts_login }
    if !signsIn { return pages.accounts_noKey }
    return program?.installed == true ? pages.accounts_signedOut : pages.accounts_notInstalled
}

public func title(of account: ProviderAccount, _ pages: any PageWords) -> String {
    let engine = engineNames[account.engine] ?? account.engine
    if account.account == "included" { return "\(engine), \(pages.accounts_included)" }
    if account.name.isEmpty { return toolNames[account.engine] ?? account.engine }
    return "\(engine), \(account.name)"
}

/// What the card says of the program of the server.
public func said(of program: ServerProgram?, _ pages: any PageWords) -> String {
    guard let program else { return pages.settingsPage_loading }
    if let problem = program.problem { return pages.general_problems[problem] ?? "" }
    if program.busy == "updating" { return pages.general_updating }
    if let newer = program.newer { return pages.general_ready(newer) }
    if program.lookedAt != nil && program.wentBack == nil { return pages.care_server_upToDate(program.version) }
    return pages.general_version(program.version)
}

/// The button of one thing that putting right found and that needs the person.
public enum Remedy: Equatable, Sendable {
    case enter(ProviderAccount)
    /// Without a way to sign it in there, the card of the accounts under the sheet installs it.
    case accounts
    case restore, clean, copy
}

public func remedy(of found: FixFound, _ accounts: [ProviderAccount]) -> Remedy? {
    guard found.state == "needs" else { return nil }
    let account = accounts.first { $0.engine == found.part && $0.command != nil }
    switch found.why {
    case "signedOut": return account.map(Remedy.enter)
    case "notThere" where toolNames[found.part] != nil: return account.map(Remedy.enter) ?? .accounts
    case "damaged": return .restore
    case "full": return .clean
    case "notCopied": return .copy
    default: return nil
    }
}

/// One thing that happened, in plain words, with its drawing and the colour of it.
public struct Happening: Sendable, Equatable {
    public var art: Art
    public var tone: String
    public var title: String
    public var detail: String
}

extension Words {
    /// When something of the past was: "Hoje, 14:33", "Ontem, 09:10", or the day when farther.
    public func writtenAt(_ at: Int64, now: Date = Date(), calendar: Calendar = .current) -> String {
        let date = Date(timeIntervalSince1970: Double(at) / 1000)
        let day = pastDay(date, now: now, calendar: calendar)
        if !calendar.isDate(date, inSameDayAs: now) && !isYesterday(date, now, calendar) { return day }
        return "\(day), \(clock(at, locale: Locale(identifier: language), calendar: calendar))"
    }

    /// The day something of the past was, on its own: "Hoje", "Ontem" or a date.
    public func pastDay(_ date: Date, now: Date = Date(), calendar: Calendar = .current) -> String {
        if calendar.isDate(date, inSameDayAs: now) { return capitalized(today) }
        if isYesterday(date, now, calendar) { return capitalized(yesterday) }
        return shortDay(date, calendar: calendar)
    }

    private func isYesterday(_ date: Date, _ now: Date, _ calendar: Calendar) -> Bool {
        calendar.date(byAdding: .day, value: -1, to: now).map { calendar.isDate(date, inSameDayAs: $0) } == true
    }
}

/// The time something took, by the minute and the hour: "40 s", "52 min", "3 h 12".
public func workTime(_ ms: Int64, locale: Locale) -> String {
    if ms < 60_000 { return took(ms, locale: locale) }
    let minutes = Int((Double(ms) / 60_000).rounded())
    if minutes < 60 { return "\(minutes) min" }
    let rest = minutes % 60
    return rest == 0 ? "\(minutes / 60) h" : "\(minutes / 60) h \(rest < 10 ? "0" : "")\(rest)"
}

/// Nothing for one from a newer server, which this app has no words for.
public func told(
    _ mark: ServerMark, _ words: any Words, _ pages: any PageWords, now: Date = Date(),
    calendar: Calendar = .current
) -> Happening? {
    let locale = Locale(identifier: words.language)
    let moment = words.writtenAt(mark.at, now: now, calendar: calendar)
    func hour(_ at: Int64) -> String { clock(at, locale: locale, calendar: calendar) }
    func happening(_ art: Art, _ tone: String, _ title: String, _ detail: String) -> Happening {
        Happening(art: art, tone: tone, title: title, detail: detail)
    }
    switch mark.what {
    case "out":
        let from = Date(timeIntervalSince1970: Double(mark.from) / 1000)
        let sameDay = calendar.isDate(from, inSameDayAs: Date(timeIntervalSince1970: Double(mark.at) / 1000))
        let between =
            sameDay
            ? pages.care_happened_sameDay(
                words.pastDay(from, now: now, calendar: calendar), hour(mark.from), hour(mark.at))
            : pages.care_checkup_server_fromTo(words.writtenAt(mark.from, now: now, calendar: calendar), moment)
        let art = mark.why == "power" ? Icons.plug : Icons.server
        return happening(art, "orange", pages.care_happened_out[mark.why ?? ""] ?? "", between)
    case "version":
        let title =
            mark.newer ? pages.care_happened_updated(mark.version) : pages.care_happened_downgraded(mark.version)
        let away = workTime(mark.at - mark.from, locale: locale)
        return happening(Icons.refresh, "blue", title, pages.care_happened_outFor(moment, away))
    case "wentBack":
        let to = words.writtenAt(mark.to, now: now, calendar: calendar)
        return happening(
            Icons.refresh, "blue", pages.care_happened_wentBack, pages.care_happened_wentBackTo(moment, to))
    case "notWentBack":
        return happening(Icons.refresh, "orange", pages.care_happened_notWentBack, moment)
    case "copied":
        let detail = pages.care_happened_sized(moment, words.fileSize(mark.bytes))
        return happening(Icons.archive, "green", pages.care_happened_copied, detail)
    case "notCopied":
        return happening(Icons.archive, "orange", pages.care_happened_notCopied, moment)
    case "repaired":
        let title = pages.care_happened_repaired(pages.care_fixing_parts[mark.part] ?? "")
        return happening(Icons.wrench, "violet", title, moment)
    case "diskShort":
        return happening(Icons.triangleAlert, "orange", pages.care_happened_diskShort, moment)
    case "serverConfirmed":
        return happening(Icons.shield, "blue", pages.care_happened_serverConfirmed(mark.server), moment)
    case "copyHandedOver":
        return happening(Icons.shield, "blue", pages.care_happened_copyHandedOver(mark.server), moment)
    default:
        return nil
    }
}

/// Whether what was typed is the name of the server, in any case.
public func names(_ typed: String, _ name: String) -> Bool {
    typed.trimmingCharacters(in: .whitespacesAndNewlines).caseInsensitiveCompare(name) == .orderedSame
}

/// A degree with as many places as say what was asked for: a city, a neighbourhood or a street.
public func rounded(_ degrees: Double, for asked: String) -> Double {
    let places = ["city": 1, "neighbourhood": 2, "street": 3][asked] ?? 1
    let scale = pow(10, Double(places))
    return (degrees * scale).rounded() / scale
}

public enum TypedLimit: Equatable, Sendable {
    /// Nothing typed: no limit.
    case none
    case amount(Double)
    case wrong
}

public func limitTyped(_ typed: String) -> TypedLimit {
    if typed.allSatisfy(\.isWhitespace) { return .none }
    guard !typed.contains("-"), let cents = centsOf(typed) else { return .wrong }
    return .amount(Double(cents) / 100)
}

/// The site a sign in opens, by its domain alone.
public func siteOf(_ address: String) -> String {
    let host = URL(string: address)?.host() ?? ""
    return host.split(separator: ".").suffix(2).joined(separator: ".")
}
