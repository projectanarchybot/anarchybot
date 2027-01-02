// What the person keeps to be written into pages: details, card, hidden words, passwords of sites and
// certificates (web/src/lib/protocol.ts). The server never sends a secret back.
package anarchy.shared.contract

import kotlinx.serialization.Serializable
import kotlinx.serialization.builtins.ListSerializer
import kotlinx.serialization.json.JsonObjectBuilder
import kotlinx.serialization.json.add
import kotlinx.serialization.json.put
import kotlinx.serialization.json.putJsonArray

/** Every command of these screens. */
internal val KEPT_COMMANDS =
    listOf("keptForPages", "putPersonalData", "putCard", "removeCard", "setCardCeilings", "setHiddenWord") +
        listOf("putSitePassword", "removeSitePassword", "importSitePasswords", "putCertificate", "removeCertificate") +
        listOf("putSecret", "removeSecret", "notesFolder", "setNotesFolder")

/** A key the bots may use without reading it; only its end is ever shown. */
@Serializable
data class Secret(
    val id: String,
    val name: String,
    val end: String = "",
    val agentIds: List<String> = emptyList(),
)

/** The folder of notes the bots read where it is, and the ones found on the computer of the server. */
@Serializable
data class NotesFolder(
    val folder: String? = null,
    val readable: Boolean = true,
    val notes: Int = 0,
    val found: List<String> = emptyList(),
)

@Serializable
data class LastUse(
    val at: Long,
    val bot: String? = null,
    val conversation: String? = null,
    val site: String? = null,
)

@Serializable
data class SitePassword(
    val id: String,
    val site: String,
    val user: String = "",
    val agentIds: List<String> = emptyList(),
    val hasKey: Boolean = false,
    val byMail: Boolean = false,
    val askEach: Boolean = false,
    val used: LastUse? = null,
)

/** What may be shown of the card. In cents of its currency; a ceiling absent is none. */
@Serializable
data class CardKept(
    val holder: String = "",
    val expiry: String = "",
    val tail: String = "",
    val currency: String = "",
    val eachLimit: Long? = null,
    val dayLimit: Long? = null,
)

/** The plain details of a person, put into forms. */
@Serializable
data class PersonalData(
    val name: String = "",
    val phone: String = "",
    val email: String = "",
    val street: String = "",
    val city: String = "",
    val region: String = "",
    val postcode: String = "",
)

@Serializable
data class Certificate(
    val id: String,
    val name: String,
    /** `person`, `company` or `other`. */
    val holder: String = "other",
    val number: String = "",
    val until: Long = 0,
    val agentIds: List<String> = emptyList(),
    val used: LastUse? = null,
)

@Serializable
data class Kept(
    val sites: List<SitePassword> = emptyList(),
    val card: CardKept? = null,
    val details: PersonalData = PersonalData(),
    val hidden: List<String> = emptyList(),
    val certificates: List<Certificate> = emptyList(),
    val certificateProblem: String? = null,
)

/** One password read from the file of a browser. */
@Serializable
data class Brought(
    val site: String,
    val user: String,
    val password: String,
)

object KeptCommands {
    fun forPages() = plain("keptForPages")

    fun putPersonalData(data: PersonalData) =
        plain("putPersonalData") { put("data", Wire.encodeToJsonElement(PersonalData.serializer(), data)) }

    fun putCard(
        number: String,
        holder: String,
        expiry: String,
    ) = plain("putCard") {
        put("number", number)
        put("holder", holder)
        put("expiry", expiry)
    }

    fun removeCard() = plain("removeCard")

    fun setCardCeilings(
        currency: String,
        eachLimit: Long?,
        dayLimit: Long?,
    ) = plain("setCardCeilings") {
        put("currency", currency)
        eachLimit?.let { put("eachLimit", it) }
        dayLimit?.let { put("dayLimit", it) }
    }

    fun setHiddenWord(
        word: String,
        hide: Boolean,
    ) = plain("setHiddenWord") {
        put("word", word)
        put("hide", hide)
    }

    /** Without a password the one there stays; so does the key, which an empty one takes away. */
    fun putSitePassword(
        id: String,
        site: String,
        user: String,
        password: String?,
        agentIds: List<String>,
        codeKey: String?,
        byMail: Boolean,
        askEach: Boolean,
    ) = plain("putSitePassword") {
        put("id", id)
        put("site", site)
        put("user", user)
        password?.let { put("password", it) }
        putIds(agentIds)
        codeKey?.let { put("codeKey", it) }
        put("byMail", byMail)
        put("askEach", askEach)
    }

    fun removeSitePassword(id: String) = plain("removeSitePassword") { put("id", id) }

    fun importSitePasswords(entries: List<Brought>) =
        plain("importSitePasswords") { put("entries", Wire.encodeToJsonElement(ListSerializer(Brought.serializer()), entries)) }

    /** The file in base64. Without one, only who may use the certificate changes. */
    fun putCertificate(
        id: String,
        file: String?,
        password: String?,
        agentIds: List<String>,
    ) = plain("putCertificate") {
        put("id", id)
        file?.let { put("file", it) }
        password?.let { put("password", it) }
        putIds(agentIds)
    }

    fun removeCertificate(id: String) = plain("removeCertificate") { put("id", id) }

    /** Without a value the one there stays. */
    fun putSecret(
        id: String,
        name: String,
        value: String?,
        agentIds: List<String>,
    ) = plain("putSecret") {
        put("id", id)
        put("name", name)
        value?.let { put("value", it) }
        putIds(agentIds)
    }

    fun removeSecret(id: String) = plain("removeSecret") { put("id", id) }

    fun notesFolder() = plain("notesFolder")

    /** Without one, the folder in use is let go. */
    fun setNotesFolder(folder: String?) = plain("setNotesFolder") { folder?.let { put("folder", it) } }

    private fun JsonObjectBuilder.putIds(ids: List<String>) = putJsonArray("agentIds") { ids.forEach { add(it) } }
}
