// The chats of Telegram, WhatsApp, Slack and Discord: connected by who owns the server and tied by
// each person (web/src/lib/protocol.ts). The server carries every code: nobody types one.
package anarchy.shared.contract

import kotlinx.serialization.Serializable
import kotlinx.serialization.json.put

/** Every command of these screens. */
internal val CHAT_COMMANDS =
    listOf("linkTelegram", "newTelegramCode", "connectTelegram", "disconnectTelegram", "telegramGroups", "allowTelegramGroup") +
        listOf("connectWhatsapp", "newWhatsappCode", "retryWhatsapp", "disconnectWhatsapp") +
        listOf("untieChat", "awaitChat", "pickChatNumber", "endChatWait")

/** A group the bot of Telegram was put in: it answers only in the ones the person lets it. */
@Serializable
data class TelegramGroup(
    val chat: String,
    val title: String = "",
    val allowed: Boolean = false,
)

object ChatCommands {
    fun linkTelegram(language: String) = plain("linkTelegram") { put("language", language) }

    fun newTelegramCode() = plain("newTelegramCode")

    fun connectTelegram(
        token: String,
        language: String,
    ) = plain("connectTelegram") {
        put("token", token)
        put("language", language)
    }

    fun disconnectTelegram() = plain("disconnectTelegram")

    fun telegramGroups() = plain("telegramGroups")

    fun allowTelegramGroup(
        chat: String,
        allowed: Boolean,
    ) = plain("allowTelegramGroup") {
        put("chat", chat)
        put("allowed", allowed)
    }

    fun connectWhatsapp(
        phoneId: String,
        token: String,
        secret: String,
        language: String,
    ) = plain("connectWhatsapp") {
        put("phoneId", phoneId)
        put("token", token)
        put("secret", secret)
        put("language", language)
    }

    fun newWhatsappCode() = plain("newWhatsappCode")

    fun retryWhatsapp() = plain("retryWhatsapp")

    fun disconnectWhatsapp() = plain("disconnectWhatsapp")

    fun untieChat(way: String) = plain("untieChat") { put("way", way) }

    fun awaitChat(way: String) = plain("awaitChat") { put("way", way) }

    fun pickChatNumber(
        way: String,
        number: Int,
    ) = plain("pickChatNumber") {
        put("way", way)
        put("number", number)
    }

    fun endChatWait(way: String) = plain("endChatWait") { put("way", way) }
}
