// Who entered, how the bots go about their work and what keeps them going when a limit is tight
// (web/src/lib/protocol.ts).
package anarchy.shared.contract

import kotlinx.serialization.Serializable
import kotlinx.serialization.json.JsonNull
import kotlinx.serialization.json.buildJsonObject
import kotlinx.serialization.json.put

/** Every command of these screens. */
internal val UPKEEP_COMMANDS = listOf("entries", "disownEntry", "setPace", "stopProgram", "setKeptPercent", "setSpare")

/** One line of who entered and what was refused. `open` while the browser it let in is still in. */
@Serializable
data class EntryLine(
    val id: Long,
    val at: Long,
    val personId: String = "",
    val by: String? = null,
    val kind: String,
    /** The browser and system, empty when there is none to say. */
    val device: String = "",
    /** `here`, `home`, `away` or empty. */
    val place: String = "",
    val times: Int = 1,
    val open: Boolean = false,
)

/** How the bots work, as picked for the whole installation. */
@Serializable
data class PaceKept(
    /** How many work at the same time. Nothing: what the computer can take. */
    val atOnce: Int? = null,
    val planFirst: Boolean = false,
    val learns: Boolean = false,
    val outsideOnTouch: Boolean = false,
    val shortcuts: Boolean = false,
    /** What `atOnce` comes to while nothing is picked. */
    val automatic: Int = 0,
)

@Serializable
data class RunningProgram(
    val pid: Long,
    val agentId: String? = null,
    val seconds: Long = 0,
    val command: String = "",
)

@Serializable
data class Spare(
    val engine: String,
    val model: String,
)

object UpkeepCommands {
    fun entries() = plain("entries")

    fun disownEntry(id: Long) = plain("disownEntry") { put("id", id) }

    /** All of it goes each time. */
    fun setPace(pace: PaceKept) =
        plain("setPace") {
            put(
                "pace",
                buildJsonObject {
                    pace.atOnce?.let { put("atOnce", it) } ?: put("atOnce", JsonNull)
                    put("planFirst", pace.planFirst)
                    put("learns", pace.learns)
                    put("outsideOnTouch", pace.outsideOnTouch)
                    put("shortcuts", pace.shortcuts)
                },
            )
        }

    fun stopProgram(pid: Long) = plain("stopProgram") { put("pid", pid) }

    fun setKeptPercent(percent: Int) = plain("setKeptPercent") { put("percent", percent) }

    /** Without one, no account answers in place of the main one. */
    fun setSpare(
        spare: Spare?,
        at: Int,
    ) = plain("setSpare") {
        spare?.let {
            put("spare", Wire.encodeToJsonElement(Spare.serializer(), it))
            put("at", at)
        }
    }
}
