// What the store asks of the server and what it is told, as web/src/shop.
package anarchy.shared.contract

import kotlinx.serialization.Serializable
import kotlinx.serialization.builtins.ListSerializer
import kotlinx.serialization.json.put

internal val STORE_COMMANDS =
    listOf(
        "linkService",
        "finishSignIn",
        "askAtTheComputer",
        "setServiceLevels",
        "unlinkService",
        "answerServiceOffer",
        "readyBots",
        "putSkill",
        "putConnector",
    )

/** A service of the store, as the table of the program or a list of the releases says it. */
@Serializable
data class ListedService(
    val key: String,
    val name: String,
    val address: String = "",
    /** `browser`, `open`, `key`, `parts`, `app`, `chat`, `vault` or `local`. */
    val enters: String = "browser",
    val registration: String? = null,
    /** The service this one is a part of, which is the only one listed. */
    val part: String? = null,
    val middle: Boolean = false,
    val subject: String = "",
    val site: String = "",
    val privacy: String? = null,
    val money: Boolean = false,
    val brazil: Boolean = false,
    val dev: Boolean = false,
    /** Told only by a list: what it is for, two sentences about it and three things to ask for. */
    val words: Map<String, List<String>>? = null,
)

/** What a list of the releases changed in the services of the store. */
@Serializable
data class StoreList(
    val services: List<ListedService> = emptyList(),
    val down: List<String> = emptyList(),
    val gone: List<String> = emptyList(),
)

@Serializable
data class Registration(
    val provider: String,
    val house: Boolean = false,
    val shown: String = "",
)

@Serializable
data class GoogleAccount(
    val name: String = "",
    val signedIn: Boolean = false,
)

@Serializable
data class GoogleApps(
    val account: String? = null,
    val mail: List<GoogleAccount> = emptyList(),
    val calendar: List<GoogleAccount> = emptyList(),
)

@Serializable
data class ChatBotState(
    val error: String? = null,
)

/** The part of the notices that says whether the bot of a chat answers. */
@Serializable
data class ChatBots(
    val discordBot: ChatBotState? = null,
)

/** Which bot uses a linked service, and how far it goes: `reads`, `asks` or `does`. Without a level, not at all. */
@Serializable
data class BotLevel(
    val agentId: String,
    val level: String? = null,
)

/** What linking a service came to: `ready`, `visit` (a page to sign in at), `unwelcome` or `atTheComputer`. */
@Serializable
data class LinkedNext(
    val state: String,
    val id: String = "",
    val path: String = "",
    val host: String = "",
)

/** A service a bot offers under its answer. */
@Serializable
data class ServiceOffer(
    val messageId: String,
    val agentId: String = "",
    val service: String,
)

/** What a bot offered ready may reach. */
@Serializable
data class Reach(
    val web: Boolean = false,
    val files: Boolean = false,
    val calendar: Boolean = false,
    val mail: Boolean = false,
    val shape: String = "",
    val color: String = "",
)

@Serializable
data class ReadyBot(
    val key: String,
    /** Only those shown in the store have it. */
    val shelf: Reach? = null,
)

object StoreCommands {
    fun linkService(
        service: String,
        house: Boolean,
    ) = plain("linkService") {
        put("service", service)
        if (house) put("house", true)
    }

    /** Finishes with the address the browser came back to. */
    fun finishSignIn(address: String) = plain("finishSignIn") { put("address", address) }

    /** A notice to who asks, to link [name] at the computer of the server. */
    fun askAtTheComputer(name: String) = plain("askAtTheComputer") { put("name", name) }

    fun setServiceLevels(
        id: String,
        levels: List<BotLevel>,
    ) = plain("setServiceLevels") {
        put("id", id)
        put("levels", Wire.encodeToJsonElement(ListSerializer(BotLevel.serializer()), levels))
    }

    fun unlinkService(id: String) = plain("unlinkService") { put("id", id) }

    fun answerServiceOffer(
        conversationId: String,
        messageId: String,
        link: Boolean,
    ) = plain("answerServiceOffer") {
        put("conversationId", conversationId)
        put("messageId", messageId)
        put("link", link)
    }

    fun readyBots() = plain("readyBots")

    /** A skill of the store, for the bots chosen. */
    fun putSkill(
        id: String,
        name: String,
        about: String,
        text: String,
        icon: String,
        color: String,
        agentIds: List<String>,
    ) = plain("putSkill") {
        put(
            "skill",
            kotlinx.serialization.json.buildJsonObject {
                put("id", id)
                put("name", name)
                put("about", about)
                put("text", text)
                put("icon", icon)
                put("color", color)
                put("version", 0)
                put("agentIds", texts(agentIds))
            },
        )
    }

    /** One added by hand, by its name and where it answers. */
    fun putConnector(
        id: String,
        name: String,
        address: String,
        on: Boolean,
    ) = plain("putConnector") {
        put("id", id)
        put("name", name)
        put("address", address)
        put("on", on)
    }
}
