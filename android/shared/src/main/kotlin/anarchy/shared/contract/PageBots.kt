// What the page of a bot keeps besides its profile: what it may do without asking, who uses it, what
// the bots did and made, and what a file of bots brings (crates/server: trusting, deeds, sharing).
package anarchy.shared.contract

import kotlinx.serialization.Serializable
import kotlinx.serialization.json.add
import kotlinx.serialization.json.addJsonObject
import kotlinx.serialization.json.put
import kotlinx.serialization.json.putJsonArray
import kotlinx.serialization.json.putJsonObject

/** Only what somebody chose: what is absent is as the level of the bot says. */
@Serializable
data class Trust(
    val areas: Map<String, String> = emptyMap(),
    /** The only sites it may open. Absent: any. */
    val sites: List<String>? = null,
    val apps: Map<String, String> = emptyMap(),
    /** The tools of each app marked as spending credits, or not. */
    val spends: Map<String, Map<String, Boolean>>? = null,
)

/** A tool of a linked app, with whether it spends credits when nobody marked it. */
@Serializable
data class AppTool(
    val name: String,
    val spends: Boolean = false,
)

@Serializable
data class BotUser(
    val id: String,
    val changes: Boolean = false,
)

/** Who uses a bot; `audience` is `mine`, `everybody` or `chosen`, and `sets` says who may change it. */
@Serializable
data class BotPeople(
    val owner: String? = null,
    val sets: Boolean = false,
    val audience: String = "mine",
    val people: List<BotUser> = emptyList(),
)

/** One thing a bot did, and what can still be done about it: `undo`, `forget`, `never` or `undone`. */
@Serializable
data class Deed(
    val id: String,
    val agentId: String? = null,
    val at: Long = 0,
    val kind: String = "",
    val title: String = "",
    val cause: String? = null,
    val back: String = "never",
)

/** Something a bot made: a `page`, a `text` or a `photo`. */
@Serializable
data class Made(
    val id: String,
    val kind: String,
    val title: String = "",
    val at: Long = 0,
    val icon: String? = null,
    val conversationId: String? = null,
)

/** One of the files the person chose, by its path inside what they chose. */
@Serializable
data class BotSource(
    val path: String,
    val text: String,
)

@Serializable
data class ShownSkill(
    val name: String,
    val about: String = "",
    val text: String = "",
    val files: List<String> = emptyList(),
)

/** A routine, which has times, or an automation, which has what sets it off. */
@Serializable
data class ShownTask(
    val name: String,
    val `when`: When? = null,
    val event: String? = null,
    val tasks: List<String> = emptyList(),
)

@Serializable
data class ShownBot(
    val name: String,
    val role: String = "",
    val shape: String = "",
    val color: String = "",
    val way: String = "",
    val skills: List<ShownSkill> = emptyList(),
    val routines: List<ShownTask> = emptyList(),
    val automations: List<ShownTask> = emptyList(),
)

/** What the chosen files bring, whole; `problem` says why nothing of them can be. */
@Serializable
data class BotsRead(
    val problem: String? = null,
    val bots: List<ShownBot> = emptyList(),
    val skills: List<ShownSkill> = emptyList(),
    /** What another program kept about the person, as text. */
    val memories: String = "",
    val ignored: List<String> = emptyList(),
    val hidden: Boolean = false,
    val long: Boolean = false,
)

object BotPageCommands {
    fun trust(agentId: String) = plain("trust") { put("agentId", agentId) }

    fun setTrust(
        agentId: String,
        trust: Trust,
    ) = plain("setTrust") {
        put("agentId", agentId)
        putJsonObject("trust") {
            putJsonObject("areas") { trust.areas.forEach { (area, level) -> put(area, level) } }
            trust.sites?.let { sites -> putJsonArray("sites") { sites.forEach { add(it) } } }
            putJsonObject("apps") { trust.apps.forEach { (app, reach) -> put(app, reach) } }
            trust.spends?.let { spends ->
                putJsonObject("spends") {
                    spends.forEach { (app, tools) -> putJsonObject(app) { tools.forEach { (tool, on) -> put(tool, on) } } }
                }
            }
        }
    }

    fun appTools(
        agentId: String,
        connectorId: String,
    ) = plain("appTools") {
        put("agentId", agentId)
        put("connectorId", connectorId)
    }

    fun botPeople(agentId: String) = plain("botPeople") { put("agentId", agentId) }

    fun setBotPeople(
        agentId: String,
        audience: String,
        people: List<BotUser>,
    ) = plain("setBotPeople") {
        put("agentId", agentId)
        put("audience", audience)
        putJsonArray("people") {
            people.forEach { one ->
                addJsonObject {
                    put("id", one.id)
                    put("changes", one.changes)
                }
            }
        }
    }

    /** Without a bot, what all of them did for the person. */
    fun deeds(agentId: String?) = plain("deeds") { agentId?.let { put("agentId", it) } }

    fun undoDeed(id: String) = plain("undoDeed") { put("id", id) }

    fun madeBy(agentId: String) = plain("madeBy") { put("agentId", agentId) }
}
