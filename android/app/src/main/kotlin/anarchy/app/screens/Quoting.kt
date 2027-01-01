// The answers a message of the person is about: chosen by "Responder", shown over the field while it
// is written and over the message once said (web/src/conversation/Quotes.svelte, QuotedAbove.svelte).
package anarchy.app.screens

import anarchy.app.ui.IconButton
import anarchy.app.ui.Say
import anarchy.shared.contract.Message
import anarchy.shared.contract.Quote
import anarchy.shared.generated.Icons
import anarchy.shared.generated.LetterSizes
import anarchy.shared.look.Icon
import anarchy.shared.look.LocalColors
import anarchy.shared.look.pageWords
import anarchy.shared.state.excerptOf
import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.runtime.Composable
import androidx.compose.runtime.saveable.listSaver
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.unit.dp

/** The server takes no more than this in one message. */
private const val MOST = 10

val QuotesSaver =
    listSaver<List<Quote>, String>(
        save = { quotes -> quotes.flatMap { listOf(it.messageId, it.piece) } },
        restore = { kept -> kept.chunked(2) { (id, piece) -> Quote(id, piece) } },
    )

fun List<Quote>.replyingTo(message: Message): List<Quote> {
    val quote = Quote(message.id, excerptOf(message.text))
    return if (quote.piece.isEmpty() || quote in this) this else (this + quote).takeLast(MOST)
}

@Composable
fun Quotes(
    quoting: List<Quote>,
    drop: (Quote) -> Unit,
) {
    val colors = LocalColors.current
    val label = pageWords().conversing_drop
    quoting.forEach { quote ->
        Row(
            Modifier
                .fillMaxWidth()
                .heightIn(min = 48.dp)
                .background(colors.field, RoundedCornerShape(16.dp))
                .padding(start = 14.dp),
            Arrangement.spacedBy(10.dp),
            Alignment.CenterVertically,
        ) {
            Icon(Icons.cornerUpLeft, colors.muted, size = 16.dp)
            Say(quote.piece, Modifier.weight(1f), LetterSizes.s13, lines = 1)
            IconButton(Icons.x, label, { drop(quote) }, drawn = 16.dp)
        }
    }
}

/** A piece of an answer, over the message of the person that is about it. */
@Composable
fun QuotedAbove(piece: String) {
    val colors = LocalColors.current
    val about = pageWords().conversing_about
    Row(
        Modifier.fillMaxWidth(0.84f).semantics(mergeDescendants = true) {},
        Arrangement.spacedBy(6.dp, Alignment.End),
        Alignment.CenterVertically,
    ) {
        Icon(Icons.cornerUpLeft, colors.muted, Modifier.semantics { contentDescription = about }, size = 14.dp)
        Say(piece, size = LetterSizes.s13, color = colors.muted, lines = 1)
    }
}
