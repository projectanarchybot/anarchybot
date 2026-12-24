// The things a walk marks for a bot to call about, which the server keeps to the minute.
package anarchy.testing

import java.time.LocalDateTime
import java.time.format.DateTimeFormatter
import java.time.temporal.ChronoUnit

/** A thing of the agenda is due at a whole minute, and then the bot calls. */
const val RINGS_MS = 150_000L

/** The whole minute a little ahead, or `later` minutes after it, as a thing says when it is due. */
fun dueSoon(later: Long = 0): String =
    LocalDateTime
        .now()
        .plusSeconds(70)
        .truncatedTo(ChronoUnit.MINUTES)
        .plusMinutes(later)
        .format(DateTimeFormatter.ofPattern("yyyy-MM-dd'T'HH:mm"))
