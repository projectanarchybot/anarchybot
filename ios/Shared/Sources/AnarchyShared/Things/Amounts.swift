// Amounts as a person types them, in cents (web/src/things/money.ts).
import Foundation

/// "1.204,50", "1,204.50" and "32" alike: a separator followed by one or two digits is the one of the cents,
/// the others only group.
public func centsOf(_ text: String) -> Int64? {
    var digits = text.filter { $0.isASCII && ($0.isNumber || $0 == "." || $0 == ",") }
    guard digits.contains(where: \.isNumber) else { return nil }
    var cents = ""
    if let at = digits.lastIndex(where: { $0 == "." || $0 == "," }) {
        let after = digits[digits.index(after: at)...]
        if (1...2).contains(after.count) {
            cents = String(after)
            digits = String(digits[..<at])
        }
    }
    let whole = Int64(digits.filter(\.isNumber)) ?? 0
    return whole * 100 + (Int64((cents + "00").prefix(2)) ?? 0)
}

/// The amount as it is typed in this language, without the symbol.
public func typedAmount(_ cents: Int64, language: String) -> String {
    (Decimal(cents) / 100).formatted(
        .number.precision(.fractionLength(2)).locale(Locale(identifier: language)))
}
