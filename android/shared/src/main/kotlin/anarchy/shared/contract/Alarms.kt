// The alarms of the phone as the server asks about them, as web/src/lib/protocol.ts declares it.
package anarchy.shared.contract

import kotlinx.serialization.SerialName
import kotlinx.serialization.Serializable

/** One ask: a phone may hear of it twice, and `id` tells that it is the same one. */
@Serializable
data class AlarmAsk(
    val id: String,
    /** `set`, `list` or `remove`. */
    @SerialName("do") val what: String,
    /** `HH:MM`, the next one, or `YYYY-MM-DDTHH:MM`, in the time of the phone. */
    val at: String? = null,
    /** A timer of so long, instead of `at`. */
    val minutes: Int? = null,
    val label: String = "",
    /** The one to take away. */
    val alarm: String? = null,
)

@Serializable
data class Alarm(
    val id: String,
    /** As the person of the phone reads it. */
    val `when`: String,
    val label: String = "",
)
