// What of a notice of the phone may leave it, decided before anything is written or sent: only the apps the
// person picked, never a code of entry, nothing that goes on or only sums up, and each one once.
package anarchy.shared.things

import anarchy.shared.contract.PhoneNotice

/** What of a posted notice is looked at; `app` is the package. */
data class Posted(
    val app: String,
    val title: String,
    val text: String,
    val ongoing: Boolean = false,
    val summary: Boolean = false,
    val progress: Boolean = false,
    val category: String? = null,
)

/** Of what is done and not of what happened. */
private val GOING_ON = setOf("transport", "navigation", "progress", "call", "service")

private val NAMES_A_CODE =
    Regex(
        "\\b(c[oó]digo|codes?|senha|password|passcode|contraseña|clave|token|otp|pin|2fa|verifica[çc][ãa]o|verification|" +
            "verificaci[oó]n|one[- ]time|log[- ]?in|sign[- ]?in|iniciar sesi[oó]n|n[ãa]o compartilhe|do not share|no compartas)\\b",
        RegexOption.IGNORE_CASE,
    )

/** A delivery is followed by a code that opens nothing. */
private val OF_A_DELIVERY =
    Regex("(c[oó]digo (de )?(rastreio|rastreamento|seguimiento)|tracking code)", RegexOption.IGNORE_CASE)

/** Four to eight digits by themselves, or two groups of three: never a part of an amount. */
private val CODE = Regex("(?<![\\d.,$€£])(?<![$€£] )\\b(\\d{4,8}|\\d{3}[ -]\\d{3})\\b(?![.,]\\d)")

fun isCodeOfEntry(
    title: String,
    text: String,
): Boolean {
    val whole = OF_A_DELIVERY.replace("$title\n$text", "")
    return NAMES_A_CODE.containsMatchIn(whole) && CODE.containsMatchIn(whole)
}

fun mayLeave(
    posted: Posted,
    own: String,
    picked: Set<String>,
): Boolean =
    posted.app != own &&
        posted.app in picked &&
        !posted.ongoing &&
        !posted.summary &&
        !posted.progress &&
        posted.category !in GOING_ON &&
        (posted.title.isNotBlank() || posted.text.isNotBlank()) &&
        !isCodeOfEntry(posted.title, posted.text)

private const val REMEMBERED = 200

/** An app posts the same notice over and over as it updates it. */
class Repeats {
    private val said =
        object : LinkedHashMap<String, Int>(16, 0.75f, true) {
            override fun removeEldestEntry(eldest: MutableMap.MutableEntry<String, Int>) = size > REMEMBERED
        }

    fun again(
        notice: String,
        title: String,
        text: String,
    ): Boolean {
        val now = 31 * title.hashCode() + text.hashCode()
        return said.put(notice, now) == now
    }
}

private const val MOST_WAITING = 200
private const val OLDEST_MS = 48L * 60 * 60 * 1000

/** What waits to be sent, as while there is no network: so many at most, and none too old. */
class NoticeQueue(
    kept: List<PhoneNotice> = emptyList(),
    private val limit: Int = MOST_WAITING,
    private val age: Long = OLDEST_MS,
) {
    private val queued = ArrayDeque(kept)

    fun add(notice: PhoneNotice) {
        queued.removeAll { it.key == notice.key }
        queued.addLast(notice)
        while (queued.size > limit) queued.removeFirst()
    }

    fun waiting(): List<PhoneNotice> = queued.toList()

    /** The next to send, the oldest first. */
    fun next(
        now: Long,
        most: Int,
    ): List<PhoneNotice> {
        queued.removeAll { it.at < now - age }
        return queued.take(most)
    }

    fun taken(sent: List<PhoneNotice>) {
        val keys = sent.mapTo(HashSet()) { it.key }
        queued.removeAll { it.key in keys }
    }

    /** Forgets what of an app waits, by its package. */
    fun drop(app: String) {
        queued.removeAll { it.key.startsWith("$app:") }
    }

    fun clear() = queued.clear()
}
