// What the page of a bot and the page of people work out from what was read and chosen (web/src/agents,
// web/src/deeds, web/src/live-pages and web/src/people).
import Foundation

/// The roles an invitation gives: neither the administrator nor one with a name.
public let invitedRoles = ["member", "viewer"]

/// How many people one link for several takes.
public let placesOfALink = 2...50

/// How it goes in an area where nothing was chosen, as the level of the bot has it.
public func usualLevel(_ autonomy: String, _ area: String) -> String {
    switch autonomy {
    case "read": "looks"
    case "careful": "prepares"
    default: area == "files" || (area == "messages" && autonomy == "act") ? "does" : "prepares"
    }
}

/// The sites written in the field, one to a line or apart by commas; none at all is any site.
public func sites(in written: String) -> [String]? {
    let found = written.split { $0 == "," || $0.isWhitespace }.map(String.init)
    return found.isEmpty ? nil : found
}

extension BotPeople {
    /// With one person using it, changing it, or, with nothing, out of it. The others stay.
    public func giving(_ person: String, _ changes: Bool?) -> BotPeople {
        var next = self
        next.audience = "chosen"
        next.people = people.filter { $0.id != person } + (changes.map { [BotUser(id: person, changes: $0)] } ?? [])
        return next
    }
}

/// What a bot made of one kind, or of all, the pinned ones first and the rest as they came.
public func shownOf(_ made: [Made], kind: String, pinned: Set<String>) -> [Made] {
    let shown = made.filter { kind == "all" || $0.kind == kind }
    return shown.filter { pinned.contains($0.id) } + shown.filter { !pinned.contains($0.id) }
}

extension BotDeed {
    public var comesBack: Bool { back == "undo" || back == "forget" }

    /// What was done, as its kind says it.
    public func said(_ pages: any PageWords) -> String { kindSaid(pages, kind, title) }

    /// Why it was done, where that is said. What no bot did is what a visit of help did.
    public func by(_ pages: any PageWords) -> String? {
        if agentId == nil { return pages.deeds_help }
        if cause == "yes" { return pages.deeds_causes_yes }
        return cause == "routine" ? pages.deeds_causes_routine : nil
    }
}

extension PayAlone {
    /// How paying stands for a bot: with the person, or by itself up to what they set.
    public func said(_ words: any Words, _ pages: any PageWords) -> String {
        guard let choice else { return pages.trust_pay }
        func amount(_ cents: Int64) -> String { words.money(Amount(cents: cents, currency: choice.currency)) }
        return pages.payAlone_upTo(amount(choice.eachLimit), amount(choice.dayLimit))
    }
}

extension Arrangement {
    /// With what was hidden or pinned here and not yet said back by the server.
    public func after(_ writes: [Write]) -> Arrangement {
        writes.reduce(self) { order, write in
            var next = order
            let fields = write.command.fields
            switch write.command.type {
            case "hide":
                let ids = (fields["agentIds"]?.items ?? []).compactMap(\.string)
                next.hidden = order.hidden.filter { !ids.contains($0) }
                if fields["hidden"]?.isYes == true { next.hidden += ids }
            case "arrange":
                guard fields["kind"]?.string == "made", let id = fields["id"]?.string else { break }
                next.made = order.made.filter { $0 != id }
                if fields["pinned"]?.isYes == true { next.made.append(id) }
            default: break
            }
            return next
        }
    }
}
