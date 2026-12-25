// The little of Markdown that answers use, cut into blocks: headings, paragraphs, lists, quotes and code.
// What is inside a line is read by the system.

public enum Block: Sendable, Equatable {
    case paragraph(String)
    case heading(String)
    case item(mark: String, text: String)
    case quote(String)
    case code(String)
}

private let fence = "```"

private func isSpace(_ one: Character) -> Bool { one == " " || one == "\t" }

/// What follows a mark and the spaces after it, when there are any.
private func after(_ rest: Substring) -> String? {
    guard rest.first.map(isSpace) == true else { return nil }
    return String(rest.drop(while: isSpace))
}

private func heading(_ line: Substring) -> String? {
    let marks = line.prefix { $0 == "#" }.count
    return (1...6).contains(marks) ? after(line.dropFirst(marks)) : nil
}

private func item(_ line: Substring) -> Block? {
    let rest = line.drop(while: isSpace)
    if let first = rest.first, "-*+".contains(first), let text = after(rest.dropFirst()) {
        return .item(mark: "•", text: text)
    }
    let digits = rest.prefix { $0.isASCII && $0.isNumber }
    guard (1...9).contains(digits.count) else { return nil }
    let then = rest.dropFirst(digits.count)
    guard let mark = then.first, mark == "." || mark == ")", let text = after(then.dropFirst()) else { return nil }
    return .item(mark: "\(digits)\(mark)", text: text)
}

public func blocks(of text: String) -> [Block] {
    var found: [Block] = []
    var paragraph: [Substring] = []
    var code: [Substring]?

    func end() {
        if !paragraph.isEmpty { found.append(.paragraph(paragraph.joined(separator: "\n"))) }
        paragraph = []
    }
    for line in text.split(separator: "\n", omittingEmptySubsequences: false) {
        let fenced = line.drop(while: isSpace).hasPrefix(fence)
        if code != nil {
            if fenced {
                found.append(.code(code?.joined(separator: "\n") ?? ""))
                code = nil
            } else {
                code?.append(line)
            }
        } else if fenced {
            end()
            code = []
        } else if line.allSatisfy(\.isWhitespace) {
            end()
        } else if let title = heading(line) {
            end()
            found.append(.heading(title))
        } else if let one = item(line) {
            end()
            found.append(one)
        } else if line.hasPrefix(">") {
            end()
            found.append(.quote(line.dropFirst().drop(while: isSpace).description))
        } else {
            paragraph.append(line)
        }
    }
    end()
    // A fence still open is an answer still arriving.
    if let code { found.append(.code(code.joined(separator: "\n"))) }
    return found
}
