// How the store stands for the person, decided as web/src/shop/services.ts and levels.ts decide it.
import Foundation

/// The services of the program, the subjects they are listed under and those shown first.
public struct ShopTable: Codable, Sendable {
    public var services: [ListedService]
    public var subjects: [String]
    public var front: [String]
}

/// A skill of our own that the store gives.
public struct ShopSkill: Codable, Sendable, Equatable, Identifiable {
    public var key: String
    public var name: String
    @Lenient public var about: String = ""
    @Lenient public var text: String = ""

    public var id: String { key }
}

/// What is said, in one language, of each service (what it is for, two sentences, three requests) and of
/// each skill.
public struct ShopSaid: Codable, Sendable {
    public var services: [String: [String]]
    public var skills: [ShopSkill]
}

extension ListedService {
    /// Of a service that came with a list, what the list says; of the others, what the program says.
    public func said(in tongue: String, _ said: ShopSaid?) -> [String] {
        words?[tongue] ?? said?.services[key] ?? []
    }
}

/// Without accents and in small letters, as people type.
public func plain(_ text: String) -> String {
    text.folding(options: [.diacriticInsensitive, .caseInsensitive], locale: nil).lowercased()
}

extension [ListedService] {
    /// The table of the program with what a list of the releases changed in it and added to it.
    public func withList(_ list: StoreList?) -> [ListedService] {
        guard let told = list?.services, !told.isEmpty else { return self }
        let byKey = Dictionary(told.map { ($0.key, $0) }) { _, last in last }
        let known = Set(map(\.key))
        return map { byKey[$0.key] ?? $0 } + told.filter { !known.contains($0.key) }
    }

    public func parts(of service: ListedService) -> [ListedService] {
        filter { $0.part == service.key }
    }

    /// What the store shows: what is for who makes programs shows to who sees everything, and what runs on
    /// the computer of the server to its owner who does. What left the list is offered to nobody. Once linked,
    /// all of them show. A part is shown by its whole.
    public func offeredTo(_ settings: StoreSettings?, advanced: Bool, owns: Bool) -> [ListedService] {
        let gone = Set(settings?.store?.gone ?? [])
        let connectors = settings?.connectors ?? []
        return filter { service in
            let offered =
                !gone.contains(service.key) && (!service.dev || advanced)
                && (service.enters != "local" || (advanced && owns))
            return service.part == nil && (offered || linkOf(service, connectors) != nil)
        }
    }
}

extension Connector {
    /// Whether it is of a service: by the key it was linked with, or by where it is.
    fileprivate func isOf(_ service: ListedService) -> Bool {
        if service.enters == "key" { return byKey != nil && address == service.address }
        return self.service == service.key || (self.service == nil && byKey == nil && address == service.address)
    }
}

/// The account of a service the person uses: their own before the house's.
public func linkOf(_ service: ListedService, _ connectors: [Connector]) -> Connector? {
    let linked = connectors.filter { $0.isOf(service) }
    return linked.first(where: \.mine) ?? linked.first
}

/// Those the person added by hand, which are of no service of the store.
public func ownOf(_ services: [ListedService], _ connectors: [Connector]) -> [Connector] {
    let here = Set(services.filter { $0.enters == "local" }.map(\.address))
    return connectors.filter { $0.service == nil && !here.contains($0.address) }
}

/// How a service stands: linked, waiting for the person to enter, or not linked.
public enum ServiceStanding: Sendable, Equatable {
    case off, linked, unfinished, ended, wrong
}

public func standingOf(_ connector: Connector?) -> ServiceStanding {
    guard let connector else { return .off }
    switch connector.error {
    case nil: return .linked
    case "signIn": return .unfinished
    case "signInAgain": return .ended
    default: return .wrong
    }
}

/// Linked only on the web: a key, a bot of a chat, what runs on the computer of the server.
private let onTheWeb: Set = ["key", "vault", "chat", "local"]
/// Opened by our one registration alone, as web/src/shop/registration.ts.
private let byUs: Set = ["google", "github", "slack"]

/// How a service is linked: from the app, only on the web, or not yet by anyone.
public enum ServiceDoor: Sendable, Equatable {
    case here, web, soon
}

/// Nil while it depends on settings that have not arrived.
public func doorOf(_ service: ListedService, _ settings: StoreSettings?) -> ServiceDoor? {
    if onTheWeb.contains(service.enters) { return .web }
    guard let wanted = service.registration else { return .here }
    guard let settings else { return nil }
    if settings.registrations.contains(where: { $0.provider == wanted }) { return .here }
    if !byUs.contains(wanted) { return .web }
    return settings.entry.providers.contains(wanted) ? .here : .soon
}

/// The same, by its connector or by what else linking it leaves.
public func standingIn(_ service: ListedService, _ services: [ListedService], _ settings: StoreSettings?)
    -> ServiceStanding
{
    guard let settings else { return .off }
    func linked(_ on: Bool) -> ServiceStanding { on ? .linked : .off }
    let google = settings.google
    switch service.enters {
    case "vault":
        return linked(settings.registrations.contains { $0.provider == service.registration })
    case "chat":
        guard let bot = settings.notices.discordBot else { return .off }
        return bot.error == nil ? .linked : .wrong
    case "app":
        return linked((service.key == "google-gmail" ? google.mail : google.calendar).contains(where: \.signedIn))
    case "parts":
        return linked(
            google.account != nil
                || services.parts(of: service).contains {
                    standingOf(linkOf($0, settings.connectors)) == .linked
                })
    default:
        return standingOf(linkOf(service, settings.connectors))
    }
}

/// Only what the person changed: the others stay as they follow their own bot.
public func changedLevels(_ saved: [BotLevel], _ chosen: [String: String]) -> [BotLevel] {
    chosen.sorted { $0.key < $1.key }.compactMap { bot, level in
        let before = saved.first { $0.agentId == bot }?.level ?? "none"
        return level == before ? nil : BotLevel(agentId: bot, level: level == "none" ? nil : level)
    }
}

private let signInReturn = "anarchybot://signin/return?"

/// The address that finishes a sign-in, out of the way back the page of the server handed to the app.
public func signInAddress(_ origin: String, _ link: String) -> String? {
    guard link.hasPrefix(signInReturn) else { return nil }
    return "\(origin)/oauth/return?\(link.dropFirst(signInReturn.count))"
}

/// Whether a path the server gave is its way out to a provider, the only one asked with the session.
public func isWayOut(_ path: String) -> Bool {
    path.hasPrefix("/oauth/go?")
}

/// A Monday: each week after it has its own highlight, the same for everybody.
private let firstWeek: TimeInterval = 1_767_571_200
private let weekSeconds: TimeInterval = 7 * 24 * 60 * 60

public func highlightOf(_ ready: [ReadyBot], _ now: Date) -> ReadyBot? {
    guard !ready.isEmpty else { return nil }
    let week = Int(((now.timeIntervalSince1970 - firstWeek) / weekSeconds).rounded(.down))
    return ready[((week % ready.count) + ready.count) % ready.count]
}

/// What a ready bot may reach, in the words of the store.
public func mayOf(_ pages: any PageWords, _ bot: ReadyBot) -> String {
    guard let reach = bot.shelf else { return "" }
    let accounts: String? =
        switch (reach.calendar, reach.mail) {
        case (true, true): pages.ready_may_calendarAndMail
        case (false, true): pages.ready_may_mail
        case (true, false): pages.ready_may_calendar
        case (false, false): nil
        }
    let parts = [
        accounts, reach.files ? pages.ready_may_files : nil, reach.web ? pages.ready_may_web : nil,
        bot.key == "money" && reach.mail ? pages.ready_may_neverPays : nil,
    ].compactMap { $0 }
    return parts.isEmpty ? pages.ready_may_listsOnly : parts.joined(separator: ". ")
}
