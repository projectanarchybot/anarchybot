// The little of Markdown that answers use: headings, paragraphs, lists, quotes, code and, inside a
// line, strong, leaning, code and links. A link opens in the browser and nowhere else.
package anarchy.app.ui

import anarchy.shared.generated.Icons
import anarchy.shared.generated.LetterSizes
import anarchy.shared.look.GeistMono
import anarchy.shared.look.LocalColors
import anarchy.shared.look.LocalWords
import anarchy.shared.look.style
import androidx.compose.foundation.background
import androidx.compose.foundation.horizontalScroll
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.text.BasicText
import androidx.compose.runtime.Composable
import androidx.compose.runtime.remember
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalClipboardManager
import androidx.compose.ui.semantics.heading
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.AnnotatedString
import androidx.compose.ui.text.LinkAnnotation
import androidx.compose.ui.text.SpanStyle
import androidx.compose.ui.text.TextLinkStyles
import androidx.compose.ui.text.buildAnnotatedString
import androidx.compose.ui.text.font.FontStyle
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextDecoration
import androidx.compose.ui.text.withLink
import androidx.compose.ui.text.withStyle
import androidx.compose.ui.unit.dp

sealed interface Block {
    class Paragraph(
        val text: String,
    ) : Block

    class Heading(
        val text: String,
    ) : Block

    class Item(
        val mark: String,
        val text: String,
    ) : Block

    class Quote(
        val text: String,
    ) : Block

    class Code(
        val text: String,
    ) : Block
}

private val HEADING = Regex("#{1,6}\\s+(.*)")
private val BULLET = Regex("\\s*[-*+]\\s+(.*)")
private val NUMBERED = Regex("\\s*(\\d{1,9}[.)])\\s+(.*)")
private const val FENCE = "```"

fun blocksOf(text: String): List<Block> {
    val blocks = mutableListOf<Block>()
    val paragraph = mutableListOf<String>()
    var code: MutableList<String>? = null

    fun end() {
        if (paragraph.isNotEmpty()) blocks += Block.Paragraph(paragraph.joinToString("\n"))
        paragraph.clear()
    }
    for (line in text.lineSequence()) {
        val fence = line.trimStart().startsWith(FENCE)
        val inside = code
        if (inside != null) {
            if (fence) {
                blocks += Block.Code(inside.joinToString("\n"))
                code = null
            } else {
                inside += line
            }
            continue
        }
        val heading = HEADING.matchEntire(line)
        val bullet = BULLET.matchEntire(line)
        val numbered = NUMBERED.matchEntire(line)
        when {
            fence -> {
                end()
                code = mutableListOf()
            }
            line.isBlank() -> end()
            heading != null -> {
                end()
                blocks += Block.Heading(heading.groupValues[1])
            }
            bullet != null -> {
                end()
                blocks += Block.Item("•", bullet.groupValues[1])
            }
            numbered != null -> {
                end()
                blocks += Block.Item(numbered.groupValues[1], numbered.groupValues[2])
            }
            line.startsWith(">") -> {
                end()
                blocks += Block.Quote(line.removePrefix(">").trim())
            }
            else -> paragraph += line
        }
    }
    end()
    // A fence still open is an answer still arriving.
    code?.let { blocks += Block.Code(it.joinToString("\n")) }
    return blocks
}

private val INLINE = Regex("`([^`]+)`|\\*\\*(.+?)\\*\\*|\\*([^*\\n]+)\\*|\\[([^\\]\\n]+)]\\((https?://[^)\\s]+)\\)|https?://[^\\s<>)\\]]+")

fun spansOf(
    text: String,
    link: SpanStyle,
): AnnotatedString =
    buildAnnotatedString {
        var from = 0
        for (found in INLINE.findAll(text)) {
            append(text.substring(from, found.range.first))
            from = found.range.last + 1
            val (code, strong, leaning, label, address) = found.destructured
            when {
                code.isNotEmpty() -> withStyle(SpanStyle(fontFamily = GeistMono)) { append(code) }
                strong.isNotEmpty() -> withStyle(SpanStyle(fontWeight = FontWeight.SemiBold)) { append(strong) }
                leaning.isNotEmpty() -> withStyle(SpanStyle(fontStyle = FontStyle.Italic)) { append(leaning) }
                else -> {
                    val url = address.ifEmpty { found.value }
                    withLink(LinkAnnotation.Url(url, TextLinkStyles(link))) { append(label.ifEmpty { url }) }
                }
            }
        }
        append(text.substring(from))
    }

@Composable
private fun Line(
    text: String,
    modifier: Modifier = Modifier,
    weight: FontWeight = FontWeight.Normal,
) {
    val colors = LocalColors.current
    val spans = remember(text, colors) { spansOf(text, SpanStyle(color = colors.blueInk, textDecoration = TextDecoration.Underline)) }
    BasicText(spans, modifier, style = LetterSizes.s16.style(colors.ink, weight))
}

@Composable
fun Markdown(
    text: String,
    modifier: Modifier = Modifier,
) {
    val colors = LocalColors.current
    val blocks = remember(text) { blocksOf(text) }
    Column(modifier.fillMaxWidth(), Arrangement.spacedBy(8.dp)) {
        blocks.forEach { block ->
            when (block) {
                is Block.Paragraph -> Line(block.text)
                is Block.Heading -> Line(block.text, Modifier.semantics { heading() }, FontWeight.SemiBold)
                is Block.Item ->
                    Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                        Say(block.mark, Modifier.widthIn(min = 14.dp), LetterSizes.s16, colors.muted)
                        Line(block.text)
                    }
                is Block.Quote -> Say(block.text, Modifier.padding(start = 12.dp), LetterSizes.s16, colors.muted)
                is Block.Code -> CodeBlock(block.text)
            }
        }
    }
}

@Suppress("DEPRECATION")
@Composable
internal fun CodeBlock(text: String) {
    val clipboard = LocalClipboardManager.current
    Row(
        Modifier.fillMaxWidth().background(LocalColors.current.field, RoundedCornerShape(14.dp)),
        verticalAlignment = Alignment.Top,
    ) {
        Say(
            text,
            Modifier.weight(1f).horizontalScroll(rememberScrollState()).padding(14.dp),
            LetterSizes.s13,
            family = GeistMono,
        )
        IconButton(Icons.copy, LocalWords.current.copy, { clipboard.setText(AnnotatedString(text)) }, drawn = 16.dp)
    }
}
