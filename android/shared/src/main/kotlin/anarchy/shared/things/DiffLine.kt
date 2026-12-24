// What changed between two texts, line by line (web/src/lib/difference.ts).
package anarchy.shared.things

/** Past this many pairs of lines the middle is shown as taken out and put in, without looking for what stayed. */
private const val MOST_PAIRS = 4_000_000L

/** `kind` is `same`, `removed` or `added`. */
data class DiffLine(
    val kind: String,
    val text: String,
)

fun difference(
    before: String,
    after: String,
): List<DiffLine> {
    val old = before.split("\n")
    val next = after.split("\n")
    var start = 0
    while (start < old.size && start < next.size && old[start] == next[start]) start++
    var end = 0
    while (end < old.size - start && end < next.size - start && old[old.size - 1 - end] == next[next.size - 1 - end]) end++

    val gone = old.subList(start, old.size - end)
    val come = next.subList(start, next.size - end)
    val rows = gone.size + 1
    val columns = come.size + 1
    // How long the common part of what is left of each side is.
    val common = if (rows.toLong() * columns <= MOST_PAIRS) IntArray(rows * columns) else null

    fun shared(
        i: Int,
        j: Int,
    ) = common?.get(i * columns + j) ?: 0
    if (common != null) {
        for (i in gone.size - 1 downTo 0) {
            for (j in come.size - 1 downTo 0) {
                common[i * columns + j] =
                    if (gone[i] == come[j]) shared(i + 1, j + 1) + 1 else maxOf(shared(i + 1, j), shared(i, j + 1))
            }
        }
    }

    val lines = mutableListOf<DiffLine>()
    old.subList(0, start).forEach { lines += DiffLine("same", it) }
    var i = 0
    var j = 0
    while (i < gone.size || j < come.size) {
        if (common != null && i < gone.size && j < come.size && gone[i] == come[j]) {
            lines += DiffLine("same", gone[i])
            i++
            j++
        } else if (i < gone.size && (j == come.size || common == null || shared(i + 1, j) >= shared(i, j + 1))) {
            lines += DiffLine("removed", gone[i++])
        } else {
            lines += DiffLine("added", come[j++])
        }
    }
    old.subList(old.size - end, old.size).forEach { lines += DiffLine("same", it) }
    return lines
}
