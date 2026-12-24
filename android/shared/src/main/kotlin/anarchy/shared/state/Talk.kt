// What a call of this app says, as far as it is shown. The same steps as web/src/calls/session.svelte.ts.
package anarchy.shared.state

import anarchy.shared.contract.CallNews

/** A muted microphone this loud, for this many pieces, is somebody speaking. */
private const val SPEAKING = 0.15f
private const val SPEAKING_PIECES = 6

data class Sentence(
    val number: Int,
    val text: String,
)

data class Talk(
    /** `calling`, `listening`, `thinking`, `speaking`, `asking` or `onHold`. */
    val state: String = "calling",
    /** What the person says, or said last. */
    val said: String = "",
    /** What of the answer is for reading, as markdown. */
    val shown: String = "",
    /** The minutes left, once the call is about to end by itself. */
    val endingSoon: Int? = null,
    val sentences: List<Sentence> = emptyList(),
    /** The number of the sentence that sounds. */
    val playing: Int = 0,
    val muted: Boolean = false,
    /** The person spoke while muted, which is told once for each time. */
    val unheard: Boolean = false,
    private val loud: Int = 0,
) {
    /** The sentence that sounds, and the one that comes after it. */
    val current: Sentence? get() = sentences.find { it.number == playing }
    val next: Sentence? get() = sentences.find { it.number > playing }

    fun after(news: CallNews): Talk =
        when (news.news) {
            "state" -> copy(state = news.state ?: state)
            "heard" -> copy(said = news.text)
            "sentence" -> copy(sentences = sentences.filter { it.number >= playing } + Sentence(news.number, news.text))
            "shown" -> copy(shown = news.markdown)
            "hush" -> hushed()
            "endingSoon" -> copy(endingSoon = news.minutes)
            else -> this
        }

    /** What was to be said after what sounds is not to be heard any more. */
    private fun hushed() = copy(sentences = sentences.filter { it.number <= playing })

    /** The line fell: the call waits for it. */
    fun fallen() = hushed().copy(state = "onHold")

    fun mute() = copy(muted = !muted, unheard = false, loud = 0)

    /** How loud a piece of the muted microphone was. */
    fun took(level: Float): Talk {
        val count = if (level > SPEAKING) loud + 1 else 0
        return copy(loud = count, unheard = unheard || count == SPEAKING_PIECES)
    }
}
