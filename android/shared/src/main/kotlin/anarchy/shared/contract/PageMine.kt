// What the screens of the settings that are the person's own ask and are told: being away, their rules,
// what goes without asking, how long a request waits, old conversations and the other app that is told
// of what ends (web/src/lib/protocol.ts).
package anarchy.shared.contract

import kotlinx.serialization.Serializable
import kotlinx.serialization.json.put

/** Every command of these screens. */
internal val MINE_COMMANDS =
    listOf("away", "goAway", "comeBack", "rules", "addRule", "removeRule", "standing", "takeBack") +
        listOf("requestWaits", "setRequestWaits", "leaving", "leaveOld", "keepOld", "ownData", "setAudioDays") +
        listOf("tell", "putTell", "removeTell", "sendTellAgain", "testNotices")

/** Somebody away: until when, and who was asked to answer for them. */
@Serializable
data class StandIn(
    val person: String,
    val delegate: String? = null,
    val accepted: Boolean = false,
    val until: Long = 0,
    val routines: Boolean = true,
)

/** `mine` is also there once over, until the person has seen what was answered for them. */
@Serializable
data class StandIns(
    val mine: StandIn? = null,
    /** Who could be asked to answer for the person. */
    val helpers: List<String> = emptyList(),
)

@Serializable
data class Rule(
    val id: String,
    val text: String = "",
)

/** One thing that goes without asking: which of the other fields it has is said by `kind`. */
@Serializable
data class Leave(
    val key: String,
    val agentId: String,
    val kind: String,
    val since: Long? = null,
    val uses: Int? = null,
    val what: String = "",
    val area: String = "",
    val name: String = "",
    val tool: String = "",
    val site: String = "",
    val eachLimit: Long = 0,
    val dayLimit: Long = 0,
    val currency: String = "",
)

@Serializable
data class Standing(
    val leaves: List<Leave> = emptyList(),
)

/** How long a request waits, in milliseconds, and whether one that waits long goes by e-mail. */
@Serializable
data class RequestWaits(
    val lasts: Long,
    val mail: Boolean = false,
    val mailAccount: Boolean = false,
)

@Serializable
data class LeavingChat(
    val conversationId: String,
    val title: String = "",
    val on: Long = 0,
)

/** Without `months` nothing leaves by itself. */
@Serializable
data class Leaving(
    val months: Int? = null,
    val conversations: List<LeavingChat> = emptyList(),
)

@Serializable
data class OwnState(
    val audioDays: Int? = null,
)

/** Where the other app is and of what it is told. */
@Serializable
data class Telling(
    val host: String,
    val routines: Boolean = false,
    val flows: Boolean = false,
    val requests: Boolean = false,
)

@Serializable
data class TellCall(
    val id: String,
    val kind: String,
    val name: String = "",
    val result: String = "",
    val at: Long = 0,
    val state: String = "",
)

/** `key` signs the calls, and comes only the one time it is made. */
@Serializable
data class Tell(
    val telling: Telling? = null,
    val calls: List<TellCall> = emptyList(),
    val key: String? = null,
)

@Serializable
data class Trial(
    val way: String,
    val here: Boolean = false,
    val why: String? = null,
)

object MineCommands {
    fun away() = plain("away")

    fun goAway(
        until: Long,
        delegate: String?,
        routines: Boolean,
    ) = plain("goAway") {
        put("until", until)
        delegate?.let { put("delegate", it) }
        put("routines", routines)
    }

    fun comeBack() = plain("comeBack")

    fun rules() = plain("rules")

    fun addRule(text: String) = plain("addRule") { put("text", text) }

    fun removeRule(id: String) = plain("removeRule") { put("id", id) }

    fun standing() = plain("standing")

    /** Without a key, all of them. */
    fun takeBack(key: String?) = plain("takeBack") { key?.let { put("key", it) } }

    fun requestWaits() = plain("requestWaits")

    fun setRequestWaits(
        lasts: Long,
        mail: Boolean,
    ) = plain("setRequestWaits") {
        put("lasts", lasts)
        put("mail", mail)
    }

    fun leaving() = plain("leaving")

    /** Without months nothing leaves. */
    fun leaveOld(months: Int?) = plain("leaveOld") { months?.let { put("months", it) } }

    fun keepOld(conversationId: String) = plain("keepOld") { put("conversationId", conversationId) }

    fun ownData() = plain("ownData")

    /** Without days every recording is kept. */
    fun setAudioDays(days: Int?) = plain("setAudioDays") { days?.let { put("days", it) } }

    /** A notice to try the channels with: the answer says where it arrived and, where not, why. */
    fun testNotices(language: String) = plain("testNotices") { put("language", language) }

    fun tell() = plain("tell")

    /** Without a link the one there is stays. */
    fun putTell(
        link: String?,
        routines: Boolean,
        flows: Boolean,
        requests: Boolean,
        newKey: Boolean,
    ) = plain("putTell") {
        link?.let { put("link", it) }
        put("routines", routines)
        put("flows", flows)
        put("requests", requests)
        put("newKey", newKey)
    }

    fun removeTell() = plain("removeTell")

    fun sendTellAgain(id: String) = plain("sendTellAgain") { put("id", id) }
}
