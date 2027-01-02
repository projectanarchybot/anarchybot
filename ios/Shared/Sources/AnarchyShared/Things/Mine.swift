// How the settings say what goes without asking, how long a request waits and where the clock of the server
// is (web/src/settings/StandingCard.svelte, WaitCard.svelte and general/zone.ts).
import Foundation

private let hourMilliseconds: Int64 = 3_600_000
private let dayMilliseconds = 24 * hourMilliseconds
private let offeredWaits = [1, 6, 24, 72, 168].map { $0 * hourMilliseconds }

extension Leave {
    /// What goes without asking, as its kind says it.
    public func said(_ words: any Words, _ pages: any PageWords) -> String {
        func amount(_ cents: Int64) -> String { words.money(Amount(cents: cents, currency: currency)) }
        switch kind {
        case "yes": return what
        case "alone": return pages.standing_alone
        case "area": return pages.standing_area(pages.areaNamed(area))
        case "app": return pages.standing_app(name)
        case "spends": return pages.standing_spends(name, tool)
        case "site": return pages.standing_site(site)
        case "pays": return pages.standing_pays(pages.payAlone_upTo(amount(eachLimit), amount(dayLimit)))
        // One from a newer server, which this app has no words for: it can still be taken back.
        default: return name.isEmpty ? what : name
        }
    }
}

extension PageWords {
    fileprivate func areaNamed(_ area: String) -> String {
        switch area {
        case "calendar": trust_areas_calendar
        case "mail": trust_areas_mail
        case "messages": trust_areas_messages
        case "purchases": trust_areas_purchases
        case "files": trust_areas_files
        default: area
        }
    }
}

/// In days where it is of whole ones, and in hours otherwise.
public func waitSaid(_ milliseconds: Int64, _ pages: any PageWords) -> String {
    if milliseconds >= dayMilliseconds && milliseconds % dayMilliseconds == 0 {
        return pages.standing_days(Int(milliseconds / dayMilliseconds))
    }
    return pages.standing_hours(max(1, Int((Double(milliseconds) / Double(hourMilliseconds)).rounded())))
}

/// The times offered, with the server's own where it is none of them.
public func waitsOffered(with chosen: Int64) -> [Int64] {
    Set(offeredWaits + [chosen]).sorted()
}

/// `said` is the long name the system gives a zone, in the language of the app: a zone as people call the
/// clock, without saying it is one.
public func clockName(_ said: String) -> String {
    said
        .replacingOccurrences(of: "^Horário (Padrão )?(de |do |da )?", with: "", options: .regularExpression)
        .replacingOccurrences(of: " (Standard )?Time$", with: "", options: .regularExpression)
}
