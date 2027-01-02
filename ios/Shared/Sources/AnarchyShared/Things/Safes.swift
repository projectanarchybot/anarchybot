// What is done with what is typed on the screens of "Seus dados", as web/src/sites does it.
import Foundation

/// An address of a site as a line says it.
public func shortSite(_ site: String) -> String {
    site.hasPrefix("https://") ? String(site.dropFirst("https://".count)) : site
}

/// What stands for a key of codes that is kept, which the server never sends back.
public let keptCodeKey = String(repeating: "•", count: 16)

/// Left as it came, the key stays; written over, it is changed; emptied, it is taken away.
public func codeKeySent(_ typed: String, kept: Bool) -> String? {
    let shown = kept ? keptCodeKey : ""
    // A touch can leave the cursor among the dots: what is typed there is the key, without them.
    let written = typed.replacingOccurrences(of: "•", with: "")
    if typed == shown || (!typed.isEmpty && written.isEmpty) { return nil }
    return written
}

/// The currencies a card may be in, by their symbol.
public let cardCurrencies: [(value: String, text: String)] = [
    ("BRL", "R$"), ("USD", "US$"), ("EUR", "€"), ("GBP", "£"),
]

/// The card as it is typed. The number lives only while the screen is open.
public struct CardTyped: Sendable {
    public var number = ""
    public var holder = ""
    public var expiry = ""
    public var currency = ""
    public var each = ""
    public var day = ""

    public init(_ kept: SavedCard?, language: String) {
        holder = kept?.holder ?? ""
        expiry = kept?.expiry ?? ""
        currency = kept?.currency ?? homeCurrency(language)
        each = kept?.eachLimit.map { typedAmount($0, language: language) } ?? ""
        day = kept?.dayLimit.map { typedAmount($0, language: language) } ?? ""
    }

    /// The ceilings of a card kept change without its number being typed again.
    public func needsNumber(_ kept: SavedCard?) -> Bool {
        guard let kept else { return true }
        return holder != kept.holder || expiry != kept.expiry
    }

    private var digits: String { number.filter { !$0.isWhitespace && $0 != "-" } }

    public func complete(_ kept: SavedCard?) -> Bool {
        !holder.isEmpty && !expiry.isEmpty && (!digits.isEmpty || !needsNumber(kept))
    }

    /// What is no amount goes as zero, which the server refuses: it never takes a ceiling away.
    private func ceiling(_ text: String) -> Int64? {
        text.allSatisfy(\.isWhitespace) ? nil : centsOf(text) ?? 0
    }

    public func commands(_ kept: SavedCard?) -> [Command] {
        let ceilings = Command.setCardCeilings(currency: currency, eachLimit: ceiling(each), dayLimit: ceiling(day))
        if digits.isEmpty && !needsNumber(kept) { return [ceilings] }
        let written = expiry.trimmingCharacters(in: .whitespaces)
        return [.putCard(number: digits, holder: holder, expiry: written), ceilings]
    }
}

/// The rows of a file of values split by commas, with quotes around the ones that need them.
private func csvRows(_ text: String) -> [[String]] {
    var all: [[String]] = []
    var row: [String] = []
    var cell = String.UnicodeScalarView()
    var quoted = false
    // By scalars: a carriage return and a new line are one character, and would not be told apart.
    var rest = text.unicodeScalars.makeIterator()
    var next = rest.next()
    while let one = next {
        next = rest.next()
        if quoted {
            if one != "\"" {
                cell.append(one)
            } else if next == "\"" {
                cell.append(one)
                next = rest.next()
            } else {
                quoted = false
            }
        } else if one == "\"" {
            quoted = true
        } else if one == "," {
            row.append(String(cell))
            cell = .init()
        } else if one == "\n" {
            all.append(row + [String(cell)])
            row = []
            cell = .init()
        } else if one != "\r" {
            cell.append(one)
        }
    }
    if !cell.isEmpty || !row.isEmpty { all.append(row + [String(cell)]) }
    return all
}

/// The address as the screens say it, or nothing where a password would travel unprotected.
private func siteAddress(_ address: String) -> String? {
    guard let url = URLComponents(string: address), let scheme = url.scheme?.lowercased(),
        var host = url.host?.lowercased(), !host.isEmpty
    else { return nil }
    let local = host == "localhost" || host == "127.0.0.1"
    guard scheme == "https" || (scheme == "http" && local) else { return nil }
    if host.hasPrefix("www.") { host.removeFirst(4) }
    if let port = url.port, port != (scheme == "https" ? 443 : 80) { host += ":\(port)" }
    return local ? "\(scheme)://\(host)" : host
}

/// The passwords in the file that Chrome, Edge, Firefox or Safari exports, one for each site and name. Nothing
/// where the file is none of those.
public func passwordsIn(_ text: String) -> [BroughtPassword]? {
    let lines = csvRows(text.hasPrefix("\u{FEFF}") ? String(text.dropFirst()) : text)
    let names = (lines.first ?? []).map { $0.trimmingCharacters(in: .whitespaces).lowercased() }
    guard let address = names.firstIndex(of: "url"), let user = names.firstIndex(of: "username"),
        let password = names.firstIndex(of: "password")
    else { return nil }
    var found: [BroughtPassword] = []
    var places: [String: Int] = [:]
    for line in lines.dropFirst() {
        let cell = { (at: Int) in at < line.count ? line[at] : "" }
        guard let site = siteAddress(cell(address)), !cell(password).isEmpty else { continue }
        let one = BroughtPassword(site: site, user: cell(user), password: cell(password))
        let key = "\(site)\n\(one.user)"
        if let place = places[key] {
            found[place] = one
        } else {
            places[key] = found.count
            found.append(one)
        }
    }
    return found
}

/// Banks are left to be chosen one by one.
public func isBank(_ site: String) -> Bool {
    let banks = #"banco|bank|itau|bradesco|santander|caixa\.|sicredi|sicoob|btgpactual|(^|\.)bb\.com|paypal|wise\.com"#
    return site.range(of: banks, options: .regularExpression) != nil
}
