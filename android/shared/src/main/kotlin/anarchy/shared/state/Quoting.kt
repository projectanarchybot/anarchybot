// The words that stand for an answer someone replies to, as the web takes them from what is on the
// screen (web/src/conversation/quoting.ts): the first sentence of the first line, without its marks.
package anarchy.shared.state

/** How much of a message stands for the whole of it. */
private const val EXCERPT = 80

private val LINK = Regex("""!?\[([^\]]*)\]\([^)]*\)""")
private val LEAD = Regex("""^(\s*([#>]+|[-*+](?=[\s*])|\d+[.)]|\[[ xX]\]))+\s*""")
private val MARKS = Regex("""\*\*|__|~~|[*`|]""")
private val SPACES = Regex("""\s+""")
private val SENTENCE_END = Regex("""(?<=[.!?…])\s""")

fun excerptOf(markdown: String): String =
    markdown
        .lineSequence()
        .filterNot { it.trimStart().startsWith("```") }
        .map { line ->
            line
                .replace(LINK, "$1")
                .replace(LEAD, "")
                .replace(MARKS, " ")
                .replace(SPACES, " ")
                .trim()
        }.firstOrNull { line -> line.any(Char::isLetterOrDigit) }
        ?.split(SENTENCE_END, limit = 2)
        ?.first()
        ?.take(EXCERPT)
        .orEmpty()
