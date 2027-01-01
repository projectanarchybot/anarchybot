// What the settings that are each person's own ask and are told: the notices, the quiet hours, the
// sound of the end, what the main bot offers and the numbers of their year (web/src/lib/protocol.ts).
package anarchy.shared.contract

import kotlinx.serialization.Serializable
import kotlinx.serialization.json.add
import kotlinx.serialization.json.put
import kotlinx.serialization.json.putJsonArray
import kotlinx.serialization.json.putJsonObject

@Serializable
data class NoticeKinds(
    val requests: Boolean = false,
    val answers: Boolean = false,
    val routines: Boolean = false,
    val limit: Boolean = false,
    val reminders: Boolean = false,
)

/** A chat of the person or of the server: whether they tied theirs, and what the service refused. */
@Serializable
data class ChatTied(
    val tied: Boolean = false,
    val error: String? = null,
)

/** What each way of telling is told, and the chats that are connected. */
@Serializable
data class Notices(
    val push: NoticeKinds = NoticeKinds(),
    val telegram: NoticeKinds = NoticeKinds(),
    val whatsapp: NoticeKinds = NoticeKinds(),
    val slack: NoticeKinds = NoticeKinds(),
    val discord: NoticeKinds = NoticeKinds(),
    val bot: ChatTied? = null,
    val number: ChatTied? = null,
    val slackBot: ChatTied? = null,
    val discordBot: ChatTied? = null,
)

/** A bot told of in its own way: `about` is `all`, `waiting` or `nothing`. */
@Serializable
data class NoticeChoice(
    val agentId: String,
    val about: String = "all",
)

/** `from` and `to` are `HH:MM`, on the `days` the hours begin on, 1 for Monday. No day: none. */
@Serializable
data class Quiet(
    val from: String,
    val to: String,
    val zone: String,
    val days: List<Int> = emptyList(),
)

/** `reach` is `calm`, `normal` or `active`. */
@Serializable
data class Offering(
    val on: Boolean = false,
    val reach: String = "normal",
    val topics: List<String> = emptyList(),
    val halved: Boolean = false,
)

@Serializable
data class BotYear(
    val agentId: String,
    val requests: Int = 0,
    val spentUsd: Double = 0.0,
)

/** The requests of each day of `year`, from the first of January; `ever`: whether there was one at all. */
@Serializable
data class MyYear(
    val year: Int,
    val days: List<Int> = emptyList(),
    val streak: Int = 0,
    val ever: Boolean = false,
    val bots: List<BotYear> = emptyList(),
)

/** The way the person has the program, of which the phone changes only the sound. */
@Serializable
data class OwnWay(
    val sounds: Boolean = false,
    val sound: String? = null,
)

object YouCommands {
    fun myYear(offset: Int) = plain("myYear") { put("offset", offset) }

    /** Read, or set when given. */
    fun offering(set: Offering? = null) =
        plain("offering") {
            set?.let {
                putJsonObject("set") {
                    put("on", it.on)
                    put("reach", it.reach)
                    putJsonArray("topics") { it.topics.forEach { topic -> add(topic) } }
                }
            }
        }

    fun quiet(set: Quiet? = null) =
        plain("quiet") {
            set?.let {
                putJsonObject("set") {
                    put("from", it.from)
                    put("to", it.to)
                    put("zone", it.zone)
                    putJsonArray("days") { it.days.forEach { day -> add(day) } }
                }
            }
        }

    /** The sound of the end of a task; without one, no sound. */
    fun sound(chime: String?) =
        plain("way") {
            putJsonObject("set") {
                put("sounds", chime != null)
                chime?.let { put("sound", it) }
            }
        }

    fun noticeChoices() = plain("noticeChoices")

    fun setNoticeChoice(
        agentId: String,
        about: String,
        exception: Boolean,
    ) = plain("setNoticeChoice") {
        put("agentId", agentId)
        put("about", about)
        put("exception", exception)
    }

    fun setNotices(
        way: String,
        kinds: NoticeKinds,
    ) = plain("setNotices") {
        put("way", way)
        putJsonObject("kinds") {
            put("requests", kinds.requests)
            put("answers", kinds.answers)
            put("routines", kinds.routines)
            put("limit", kinds.limit)
            put("reminders", kinds.reminders)
        }
    }

    fun setLinkCards(on: Boolean) = plain("setLinkCards") { put("on", on) }

    fun setMode(advanced: Boolean) = plain("setMode") { put("advanced", advanced) }
}

val YOU_COMMANDS =
    listOf("myYear", "offering", "quiet", "way", "noticeChoices", "setNoticeChoice", "setNotices", "setLinkCards", "setMode")
