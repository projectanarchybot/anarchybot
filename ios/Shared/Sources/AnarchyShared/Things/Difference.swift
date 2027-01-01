// What changed between two texts, line by line (web/src/lib/difference.ts).

/// Past this many pairs of lines the middle is shown as taken out and put in, without looking for what stayed.
private let mostPairs = 4_000_000

public struct DiffLine: Sendable, Equatable {
    public enum Kind: Sendable { case same, removed, added }

    public let kind: Kind
    public let text: String
}

public func difference(_ before: String, _ after: String) -> [DiffLine] {
    let old = before.split(separator: "\n", omittingEmptySubsequences: false).map(String.init)
    let next = after.split(separator: "\n", omittingEmptySubsequences: false).map(String.init)
    var start = 0
    while start < old.count && start < next.count && old[start] == next[start] { start += 1 }
    var end = 0
    while end < old.count - start && end < next.count - start && old[old.count - 1 - end] == next[next.count - 1 - end]
    {
        end += 1
    }

    let gone = Array(old[start..<old.count - end])
    let come = Array(next[start..<next.count - end])
    let rows = gone.count + 1
    let columns = come.count + 1
    // How long the common part of what is left of each side is; nothing when there are too many to compare.
    var common = rows * columns <= mostPairs ? [Int](repeating: 0, count: rows * columns) : []
    if !common.isEmpty {
        for i in stride(from: gone.count - 1, through: 0, by: -1) {
            for j in stride(from: come.count - 1, through: 0, by: -1) {
                common[i * columns + j] =
                    gone[i] == come[j]
                    ? common[(i + 1) * columns + j + 1] + 1
                    : max(common[(i + 1) * columns + j], common[i * columns + j + 1])
            }
        }
    }

    var lines = old[..<start].map { DiffLine(kind: .same, text: $0) }
    var i = 0
    var j = 0
    while i < gone.count || j < come.count {
        if !common.isEmpty && i < gone.count && j < come.count && gone[i] == come[j] {
            lines.append(DiffLine(kind: .same, text: gone[i]))
            i += 1
            j += 1
        } else if i < gone.count
            && (j == come.count || common.isEmpty || common[(i + 1) * columns + j] >= common[i * columns + j + 1])
        {
            lines.append(DiffLine(kind: .removed, text: gone[i]))
            i += 1
        } else {
            lines.append(DiffLine(kind: .added, text: come[j]))
            j += 1
        }
    }
    lines += old[(old.count - end)...].map { DiffLine(kind: .same, text: $0) }
    return lines
}
