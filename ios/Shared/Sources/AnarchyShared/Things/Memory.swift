// What is said of the things the bots know of the person, and what was written and not yet confirmed
// (web/src/about).
import Foundation

extension [Fact] {
    /// As they will be once what was written is done. `archived` are those of the ones forgotten.
    public func after(_ writes: [Write], archived: Bool) -> [Fact] {
        writes.reduce(self) { facts, write in
            let command = write.command
            guard let id = command.fields["id"]?.string else { return facts }
            let changed = { (change: (inout Fact) -> Void) in
                facts.map { fact in
                    var next = fact
                    if next.id == id { change(&next) }
                    return next
                }
            }
            switch command.type {
            case "removeMemoryNote": return archived ? facts : facts.filter { $0.id != id }
            case "restoreFact": return archived ? facts.filter { $0.id != id } : facts
            case "confirmFact": return changed { $0.confirmed = true }
            case "pinFact": return changed { $0.pinned = command.fields["pinned"] == .flag(true) }
            case "correctFact":
                return changed {
                    $0.text = command.fields["text"]?.string ?? $0.text
                    $0.subject = command.fields["subject"]?.string ?? $0.subject
                }
            default: return facts
            }
        }
    }
}

private func answeredIds(_ writes: [Write], _ type: String) -> Set<String> {
    Set(writes.filter { $0.command.type == type }.compactMap { $0.command.fields["id"]?.string })
}

extension [Proposal] {
    public func answered(_ writes: [Write]) -> [Proposal] {
        let gone = answeredIds(writes, "answerProposal")
        let imports = writes.contains { $0.command.type == "answerImports" }
        return filter { !gone.contains($0.id) && !(imports && $0.origin == "imported") }
    }
}

extension [Finding] {
    public func decided(_ writes: [Write]) -> [Finding] {
        let gone = answeredIds(writes, "answerFinding")
        return filter { !gone.contains($0.id) }
    }
}

private let kilo = 1024.0

extension Words {
    /// "março", with its year when it is another.
    public func monthSaid(_ at: Int64, today: Date = Date(), calendar: Calendar = .current) -> String {
        let date = Date(timeIntervalSince1970: Double(at) / 1000)
        let month = monthName(date, calendar: calendar)
        let year = calendar.component(.year, from: date)
        if year == calendar.component(.year, from: today) { return month }
        return language.hasPrefix("pt") ? "\(month) de \(year)" : "\(month) \(year)"
    }

    /// "820 KB", "1,4 MB".
    public func fileSize(_ bytes: Int64) -> String {
        let size = Double(bytes)
        if size < kilo { return "\(bytes) B" }
        let said = { (value: Double, places: Int) in
            value.formatted(.number.precision(.fractionLength(0...places)).locale(locale))
        }
        if size < kilo * kilo { return "\(said(size / kilo, 0)) KB" }
        if size < kilo * kilo * kilo { return "\(said(size / (kilo * kilo), 1)) MB" }
        return "\(said(size / (kilo * kilo * kilo), 1)) GB"
    }
}

/// The last characters of the number of a document, which is all that is told of it without asking.
extension Item {
    public var numberEnds: String? {
        if case .object(let number)? = data["number"], let ends = number["ends"]?.string, !ends.isEmpty {
            ends
        } else {
            nil
        }
    }
}
