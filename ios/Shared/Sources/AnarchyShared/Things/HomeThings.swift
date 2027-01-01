// What the first screen says of the day, the flows going on and the routines of who has been away.
import Foundation

private let dayLong: Int64 = 86_400_000

/// How a Pix code to be pasted begins.
private let pix = "000201"

extension Away {
    /// To the nearest day, as the web counts them.
    public func daysLeft(at now: Int64) -> Int {
        Int((pausesAt - now + dayLong / 2) / dayLong)
    }
}

extension [Item] {
    /// What is left to do on `day`. A meal of the menu is no thing to do.
    public func dueToday(_ day: String) -> [Item] {
        filter { $0.kind != "meal" && $0.day == day && $0.doneAt == nil }
    }
}

extension Item {
    /// The amount and the place, and the first line of the text.
    public func dueNote(_ words: any Words) -> String {
        let line = text.split(separator: "\n", omittingEmptySubsequences: false).first.map(String.init)
        return [amount.map { words.price($0) }, data["where"]?.string, line].compactMap(\.self)
            .filter { !$0.isEmpty }
            .joined(separator: ". ")
    }

    /// What the button that copies its code is called, when it has one.
    public func payLabel(_ words: any Words) -> String? {
        data["pay_code"]?.string.map { $0.hasPrefix(pix) ? words.homePage_copyPix : words.homePage_copyCode }
    }
}

extension FlowRun {
    /// One for each step: done, or being done while the run goes on.
    public var lit: [Bool] {
        steps.map { $0.state == "done" || (["doing", "waiting"].contains($0.state) && state == "running") }
    }
}
