// The lists of the person, as the index of the lists counts them (web/src/things/ListsPage.svelte).
import Foundation

/// Each once whatever the case it was written in, with what of it still waits.
public func ownLists(_ counts: [KindCount]) -> [KindCount] {
    var found: [KindCount] = []
    for one in counts where one.kind == "entry" || one.kind == "list" {
        let open = one.kind == "entry" ? one.open : 0
        if let at = found.firstIndex(where: { $0.list.lowercased() == one.list.lowercased() }) {
            found[at].open += open
            found[at].everybody = found[at].everybody || one.everybody
        } else {
            var first = one
            first.open = open
            found.append(first)
        }
    }
    return found
}

/// "café, ovos e pão" as the things meant.
public func splitMany(_ text: String, language: String) -> [String] {
    let and = language.hasPrefix("pt") ? " e " : " and "
    return text.split { ",;\n".contains($0) }
        .flatMap { $0.replacingOccurrences(of: and, with: "\n", options: .caseInsensitive).split(separator: "\n") }
        .map { $0.trimmingCharacters(in: .whitespaces) }
        .filter { !$0.isEmpty }
}

private let amountFirst =
    "^(\\d+(?:[.,]\\d+)?\\s*(?:pacotes?|packs?|litros?|l|kg|g|un|unidades?|caixas?|boxes?|latas?|cans?|garrafas?|"
    + "bottles?|dúzias?|dozen)?)\\s+(?:de |of )?(.+)$"

/// "2 pacotes de café": of what, and how much.
public func quantityOf(_ text: String) -> (title: String, quantity: String?) {
    let capitalized = { (words: Substring) in words.prefix(1).uppercased() + words.dropFirst() }
    guard let pattern = try? NSRegularExpression(pattern: amountFirst, options: .caseInsensitive),
        let found = pattern.firstMatch(in: text, range: NSRange(text.startIndex..., in: text)),
        let quantity = Range(found.range(at: 1), in: text), let title = Range(found.range(at: 2), in: text)
    else { return (capitalized(text[...]), nil) }
    return (capitalized(text[title]), text[quantity].trimmingCharacters(in: .whitespaces))
}
