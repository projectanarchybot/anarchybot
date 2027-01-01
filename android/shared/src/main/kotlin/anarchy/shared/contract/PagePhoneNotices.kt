// The notices of the phone as the server takes them and shows them back (web/src/lib/protocol.ts).
package anarchy.shared.contract

import kotlinx.serialization.Serializable
import kotlinx.serialization.builtins.ListSerializer
import kotlinx.serialization.json.put

/** `key` is the same each time the same notice is sent; it begins with the package of its app. */
@Serializable
data class PhoneNotice(
    val key: String,
    val app: String,
    val title: String = "",
    val text: String = "",
    val at: Long,
)

/** One as its person sees it, in the days it is kept; `itemId` while what it became is there. */
@Serializable
data class KeptNotice(
    val id: Long,
    val app: String = "",
    val title: String = "",
    val text: String = "",
    val at: Long = 0,
    val became: String? = null,
    val itemId: String? = null,
)

object NoticeCommands {
    fun take(notices: List<PhoneNotice>) =
        plain("takePhoneNotices") {
            put("notices", Wire.encodeToJsonElement(ListSerializer(PhoneNotice.serializer()), notices))
        }

    fun kept() = plain("phoneNotices")
}

val NOTICE_COMMANDS = listOf("takePhoneNotices", "phoneNotices")
