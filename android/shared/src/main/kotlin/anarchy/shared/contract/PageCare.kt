// What the card with everything of the server asks of it (web/src/care). The names are those of
// `Command` in crates/server/src/wire.rs, which a test holds this against.
package anarchy.shared.contract

import kotlinx.serialization.Serializable
import kotlinx.serialization.json.put

/** Every command of this card. */
internal val CARE_COMMANDS =
    listOf("space", "cleanSpace", "happened", "fix", "fixing", "copies", "backUp", "downloadCopy", "removeServer", "giveUpRemoval") +
        listOf("moments", "ahead", "goBack", "answerCopyAsk") +
        listOf("general", "lookProgram", "updateProgram", "setBotsPaused", "postponeRestart")

@Serializable
data class Space(
    val total: Long = 0,
    val used: Long = 0,
    /** What can be had again. */
    val cleanable: Long = 0,
)

/** `state` is `fine`, `fixed` or `needs`, and only the last one says `why`. */
@Serializable
data class FixFound(
    val part: String,
    val state: String,
    val why: String? = null,
)

/** The looking that goes on, or how the last one ended. */
@Serializable
data class Fixing(
    val running: Boolean = false,
    val now: String? = null,
    val found: List<FixFound> = emptyList(),
)

/** One thing that happened to the server: `what` says which of the others it holds. */
@Serializable
data class ServerMark(
    val at: Long = 0,
    val what: String,
    val from: Long = 0,
    val to: Long = 0,
    val why: String? = null,
    val version: String = "",
    val newer: Boolean = false,
    val bytes: Long = 0,
    val part: String = "",
    val server: String = "",
)

@Serializable
data class Happened(
    val marks: List<ServerMark> = emptyList(),
)

/** The part of how the program stands that the card shows. */
@Serializable
data class ServerProgram(
    val version: String = "",
    val latest: String? = null,
    val lookedAt: Long? = null,
    val contained: Boolean = false,
    val busy: String? = null,
    val problem: String? = null,
    val wentBack: GoneBack? = null,
) {
    /** A newer version, apart from the one that was just gone back from, which is no news. */
    val newer: String? get() = latest.takeIf { it != wentBack?.version }
}

@Serializable
data class GoneBack(
    val version: String = "",
)

@Serializable
data class General(
    val program: ServerProgram? = null,
)

/** Whether the copies already go somewhere. */
@Serializable
data class CopiesSent(
    val sends: Boolean = false,
)

@Serializable
data class CopyAddress(
    val address: String,
)

/** A moment worth going back to, as before something was erased. */
@Serializable
data class MomentPoint(
    val at: Long,
    val name: String = "",
)

@Serializable
data class Went(
    val failed: Boolean = false,
)

@Serializable
data class Moments(
    val points: List<MomentPoint> = emptyList(),
    val went: Went? = null,
)

/** What going back to `at` leaves out, the first of it of when, and how many are using the server. */
@Serializable
data class Ahead(
    val at: Long,
    val messages: Int = 0,
    val files: Int = 0,
    val first: Long? = null,
    val people: Int = 1,
)

object CareCommands {
    fun space() = plain("space")

    fun cleanSpace() = plain("cleanSpace")

    fun happened() = plain("happened")

    /** Starts to look at everything, unless that is going on. */
    fun fix() = plain("fix")

    fun fixing() = plain("fixing")

    fun copies() = plain("copies")

    fun backUp() = plain("backUp")

    fun downloadCopy() = plain("downloadCopy")

    /** Nothing is erased for five minutes, in which `giveUpRemoval` stops it. */
    fun removeServer(
        name: String,
        copy: Boolean,
        code: String? = null,
    ) = plain("removeServer") {
        put("name", name)
        put("copy", copy)
        code?.let { put("code", it) }
    }

    fun giveUpRemoval() = plain("giveUpRemoval")

    fun moments() = plain("moments")

    fun ahead(at: Long) = plain("ahead") { put("at", at) }

    /** Puts everything back as it was at `at`, and starts again. */
    fun goBack(at: Long) = plain("goBack") { put("at", at) }

    fun answerCopyAsk(
        id: String,
        yes: Boolean,
    ) = plain("answerCopyAsk") {
        put("id", id)
        put("yes", yes)
    }

    fun general() = plain("general")

    fun lookProgram() = plain("lookProgram")

    fun updateProgram() = plain("updateProgram")

    fun setBotsPaused(paused: Boolean) = plain("setBotsPaused") { put("paused", paused) }

    fun postponeRestart() = plain("postponeRestart")
}
