// How the store stands for the person, decided as web/src/shop/services.ts and levels.ts decide it.
package anarchy.shared.things

import anarchy.shared.contract.BotLevel
import anarchy.shared.contract.Connector
import anarchy.shared.contract.ListedService
import anarchy.shared.contract.ServerSettings
import anarchy.shared.contract.StoreList
import kotlinx.serialization.Serializable
import java.text.Normalizer

/** The services of the program, the subjects they are listed under and those shown first. */
@Serializable
data class ShopTable(
    val services: List<ListedService>,
    val subjects: List<String>,
    val front: List<String>,
)

/** A skill of our own that the store gives. */
@Serializable
data class ShopSkill(
    val key: String,
    val name: String,
    val about: String = "",
    val text: String = "",
)

/** What is said, in one language, of each service (what it is for, two sentences, three requests) and of each skill. */
@Serializable
data class ShopSaid(
    val services: Map<String, List<String>>,
    val skills: List<ShopSkill>,
)

/** Of a service that came with a list, what the list says; of the others, what the program says. */
fun ListedService.saidIn(
    tongue: String,
    said: ShopSaid?,
): List<String> = words?.get(tongue) ?: said?.services?.get(key).orEmpty()

/** Without accents nor capitals. */
fun plain(text: String) =
    Normalizer
        .normalize(text, Normalizer.Form.NFD)
        .replace(Regex("\\p{M}+"), "")
        .lowercase()

/** The table of the program with what a list of the releases changed in it and added to it. */
fun List<ListedService>.withList(list: StoreList?): List<ListedService> {
    val told = list?.services.orEmpty().associateBy { it.key }
    if (told.isEmpty()) return this
    val known = mapTo(HashSet()) { it.key }
    return map { told[it.key] ?: it } + told.values.filterNot { it.key in known }
}

fun List<ListedService>.partsOf(service: ListedService) = filter { it.part == service.key }

/** Whether a connector is of a service: by the key it was linked with, or by where it is. */
private fun Connector.isOf(service: ListedService): Boolean {
    if (service.enters == "key") return byKey != null && address == service.address
    return this.service == service.key || (this.service == null && byKey == null && address == service.address)
}

/** The account of a service the person uses: their own before the house's. */
fun linkOf(
    service: ListedService,
    connectors: List<Connector>,
): Connector? {
    val linked = connectors.filter { it.isOf(service) }
    return linked.find { it.mine } ?: linked.firstOrNull()
}

/** Those the person added by hand, which are of no service of the store. */
fun ownOf(
    services: List<ListedService>,
    connectors: List<Connector>,
): List<Connector> {
    val here = services.filter { it.enters == "local" }.mapTo(HashSet()) { it.address }
    return connectors.filter { it.service == null && it.address !in here }
}

/** How a service stands: linked, waiting for the person to enter, or not linked. */
enum class Standing { Off, Linked, Unfinished, Ended, Wrong }

fun standingOf(connector: Connector?): Standing =
    when {
        connector == null -> Standing.Off
        connector.error == "signIn" -> Standing.Unfinished
        connector.error == "signInAgain" -> Standing.Ended
        connector.error != null -> Standing.Wrong
        else -> Standing.Linked
    }

/** Linked only on the web: a key, a bot of a chat, what runs on the computer of the server. */
private val ON_THE_WEB = setOf("key", "vault", "chat", "local")

/** Opened by our one registration alone, as web/src/shop/registration.ts. */
private val BY_US = setOf("google", "github", "slack")

/** How a service is linked: from the app, only on the web, or not yet by anyone. */
enum class Door { Here, Web, Soon }

/** Null while it depends on settings that have not arrived. */
fun doorOf(
    service: ListedService,
    settings: ServerSettings?,
): Door? {
    if (service.enters in ON_THE_WEB) return Door.Web
    val wanted = service.registration ?: return Door.Here
    if (settings == null) return null
    if (settings.registrations.any { it.provider == wanted }) return Door.Here
    if (wanted !in BY_US) return Door.Web
    return if (wanted in settings.entry.providers) Door.Here else Door.Soon
}

/** The same, by its connector or by what else linking it leaves. */
fun standingIn(
    service: ListedService,
    services: List<ListedService>,
    settings: ServerSettings?,
): Standing {
    settings ?: return Standing.Off

    fun linked(on: Boolean) = if (on) Standing.Linked else Standing.Off
    val google = settings.google
    return when (service.enters) {
        "vault" -> linked(settings.registrations.any { it.provider == service.registration })
        "chat" -> {
            val bot = settings.notices.discordBot ?: return Standing.Off
            if (bot.error == null) Standing.Linked else Standing.Wrong
        }
        "app" -> linked((if (service.key == "google-gmail") google.mail else google.calendar).any { it.signedIn })
        "parts" ->
            linked(
                google.account != null ||
                    services.partsOf(service).any { standingOf(linkOf(it, settings.connectors)) == Standing.Linked },
            )
        else -> standingOf(linkOf(service, settings.connectors))
    }
}

/**
 * What the store shows: what is for who makes programs shows to who sees everything, and what runs on the
 * computer of the server to its owner who does. What left the list is offered to nobody. Once linked, all of
 * them show. A part is shown by its whole.
 */
fun List<ListedService>.offeredTo(
    settings: ServerSettings?,
    advanced: Boolean,
    owns: Boolean,
): List<ListedService> {
    val gone =
        settings
            ?.store
            ?.gone
            .orEmpty()
            .toSet()
    val connectors = settings?.connectors.orEmpty()
    return filter { service ->
        val offered = service.key !in gone && (!service.dev || advanced) && (service.enters != "local" || (advanced && owns))
        service.part == null && (offered || linkOf(service, connectors) != null)
    }
}

/** Only what the person changed: the others stay as they follow their own bot. */
fun changedLevels(
    saved: List<BotLevel>,
    chosen: Map<String, String>,
): List<BotLevel> =
    chosen.mapNotNull { (bot, level) ->
        val before = saved.find { it.agentId == bot }?.level ?: "none"
        if (level == before) null else BotLevel(bot, level.takeIf { it != "none" })
    }

private const val SIGN_IN_RETURN = "anarchybot://signin/return?"

/** The address that finishes a sign-in, out of the way back the page of the server handed to the app. */
fun signInAddress(
    origin: String,
    link: String,
): String? = link.takeIf { it.startsWith(SIGN_IN_RETURN) }?.let { "$origin/oauth/return?${it.removePrefix(SIGN_IN_RETURN)}" }
