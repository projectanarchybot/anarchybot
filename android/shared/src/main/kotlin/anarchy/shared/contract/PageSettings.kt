// What the server says of the money spent, of the limits of the accounts, of who is let in and of
// the devices that are in (crates/server: usage, limits, people).
package anarchy.shared.contract

import kotlinx.serialization.Serializable
import kotlinx.serialization.builtins.ListSerializer
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.add
import kotlinx.serialization.json.encodeToJsonElement
import kotlinx.serialization.json.put
import kotlinx.serialization.json.putJsonArray
import kotlinx.serialization.json.putJsonObject

@Serializable
data class AgentUsage(
    val agentId: String,
    val turns: Int = 0,
    val spentUsd: Double = 0.0,
    val estimated: Boolean = false,
    /** Some of it ran on a model whose cost is not known, which `spentUsd` leaves out. */
    val unpriced: Boolean = false,
    val limitUsd: Double? = null,
)

/** `source` is `conversation`, `unattended` or `team`. */
@Serializable
data class SourceUsage(
    val source: String,
    val spentUsd: Double = 0.0,
    val estimated: Boolean = false,
)

/** A month where the person is; `days` is what was spent in each. */
@Serializable
data class MonthUsage(
    val spentUsd: Double = 0.0,
    val estimated: Boolean = false,
    val limitUsd: Double? = null,
    val days: List<Double> = emptyList(),
    val agents: List<AgentUsage> = emptyList(),
    val sources: List<SourceUsage> = emptyList(),
)

/** A usage window of an account. What is absent is unknown. */
@Serializable
data class LimitWindow(
    val name: String? = null,
    val minutes: Int? = null,
    val usedPercent: Double? = null,
    val resetsAt: Long? = null,
    val seenAt: Long = 0,
    val runsOutAt: Long? = null,
)

/** `state` is `fine`, `signedOut`, `unknown` or `limited`, until `until` when that is known. */
@Serializable
data class AccountLimit(
    val id: String,
    val engine: String? = null,
    val name: String = "",
    /** Where a service of models answers, which tells whose it is. */
    val address: String? = null,
    val plan: String? = null,
    val inUse: Boolean = false,
    val included: Boolean = false,
    val windows: List<LimitWindow> = emptyList(),
    val stale: Boolean = false,
    val keyEnd: String? = null,
    val spentUsd: Double? = null,
    val estimated: Boolean = false,
    val state: String = "unknown",
    val until: Long? = null,
)

/** A device that is in; `by` is who it is of, absent for the owner. */
@Serializable
data class Device(
    val id: String,
    val name: String = "",
    val at: Long = 0,
    val current: Boolean = false,
    val by: String? = null,
)

/** A linked app of the server, by the name the person gave it. */
@Serializable
data class Connector(
    val id: String,
    val name: String = "",
    val address: String = "",
    val on: Boolean = true,
    val tools: Int? = null,
    /** `offline`, `refused`, `signIn` or `signInAgain`. */
    val error: String? = null,
    val byKey: JsonObject? = null,
    /** Its key in the store, when it came from there. */
    val service: String? = null,
    /** `moved`, `down` or `unchecked`, against the list of the store. */
    val listing: String? = null,
    /** The person's own account, not the house's. */
    val mine: Boolean = false,
    /** The picture of its site is at `/connectors/{id}/icon`. */
    val icon: Boolean = false,
    val bots: List<BotLevel> = emptyList(),
)

/** One of the accounts of Claude Code or Codex. `account`: how it answers, `login`, `key` or `included`. */
@Serializable
data class Account(
    val id: String,
    val engine: String,
    val name: String = "",
    val chosen: Boolean = false,
    val account: String? = null,
    val keyEnd: String? = null,
    /** Absent where only API keys are taken. */
    val command: String? = null,
)

/** How one of those programs stands. `broken`: it is there and does not open. */
@Serializable
data class Program(
    val engine: String,
    val installed: Boolean = false,
    val version: String? = null,
    val broken: Boolean = false,
    /** How it is signed in, absent while it is not. */
    val account: String? = null,
)

/** How signing an account in goes. `step`: `starting`, `waiting`, `checking`, `done` or `failed`. */
@Serializable
data class AccountEntry(
    val id: String,
    val step: String,
    /** The page of the maker where the person signs in. */
    val address: String? = null,
    /** What the person types on that page, of Codex and of another tool. */
    val code: String? = null,
    val failure: String? = null,
    /** The page already has the code, by its address. */
    val codeCarried: Boolean = false,
    /** Where the person turns on what their account refused. */
    val setting: String? = null,
)

/** The installation that runs. `step`: `download`, `wait` or `check`. */
@Serializable
data class Installation(
    val id: String,
    val done: Long = 0,
    val total: Long? = null,
    val step: String = "download",
    val failed: String? = null,
)

/** A newer version of one of the two programs. */
@Serializable
data class NewerProgram(
    val engine: String,
    val newer: String,
)

/** The part of how the tools stand that the accounts show. */
@Serializable
data class ProgramNews(
    val installing: Installation? = null,
    val programs: List<NewerProgram> = emptyList(),
)

/** The part of the settings of the server these pages show. */
@Serializable
data class ServerSettings(
    val limitUsd: Double? = null,
    val dayLimitUsd: Double? = null,
    val sessions: List<Device> = emptyList(),
    val connectors: List<Connector> = emptyList(),
    val accounts: List<Account> = emptyList(),
    val engines: List<Program> = emptyList(),
    val store: StoreList? = null,
    val registrations: List<Registration> = emptyList(),
    val entry: EntryOffered = EntryOffered(),
    val google: GoogleApps = GoogleApps(),
    val notices: Notices = Notices(),
    /** Whether the links the bots send show their titles. */
    val linkCards: Boolean = false,
    /** `here`, `away`, `docker` or `server`: where whoever asks stands for adding a program of its computer. */
    val programs: String? = null,
    val backup: LastCopy? = null,
    val terminal: TerminalState? = null,
    val secrets: List<Secret> = emptyList(),
    /** The part of each limit, in percent, kept for the person's own conversations. */
    val keptPercent: Int = 0,
    val spare: Spare? = null,
    /** The percent of a limit left from which the spare one answers. 0: only at the end. */
    val spareAt: Int = 0,
)

/** The part of the copies the card of the server shows. */
@Serializable
data class LastCopy(
    val at: Long? = null,
    val failed: Boolean = false,
    val copies: List<KeptBackup> = emptyList(),
)

/** One of the backups kept. `before`: made on going back, of what there was then. */
@Serializable
data class KeptBackup(
    val name: String,
    val at: Long,
    val bytes: Long = 0,
    val before: Boolean = false,
)

/** `needsCode`: what turns it on, and what removes the server, takes the person saying again it is them. */
@Serializable
data class TerminalState(
    val needsCode: Boolean = false,
)

/** With `places` over one it is a link for several, `used` of which came in. */
@Serializable
data class Invitation(
    val id: String,
    val label: String = "",
    val role: String = "member",
    val endsAt: Long = 0,
    val places: Int = 1,
    val used: Int = 0,
)

@Serializable
data class NamedRole(
    val id: String,
    val name: String = "",
    val role: String = "member",
    /** Whether it authorizes requests and spending. */
    val answers: Boolean = false,
    /** The bots it may use; absent: all of them. */
    val bots: List<String>? = null,
)

/** `public` says whether a link works on other computers. */
@Serializable
data class People(
    val you: String = "",
    val people: List<Person> = emptyList(),
    val invitations: List<Invitation> = emptyList(),
    val roles: List<NamedRole> = emptyList(),
    val public: Boolean = false,
)

object SettingsCommands {
    /** What a month, in `YYYY-MM`, spent; `offset` is how far the clock is from UTC, in minutes. */
    fun usage(
        month: String,
        offset: Int,
    ) = plain("usage") {
        put("month", month)
        put("offset", offset)
    }

    fun useAccount(id: String) = plain("useAccount") { put("id", id) }

    fun accountEnter(id: String) = plain("accountEnter") { put("id", id) }

    fun accountEntry(id: String) = plain("accountEntry") { put("id", id) }

    fun accountCode(
        id: String,
        code: String,
    ) = plain("accountCode") {
        put("id", id)
        put("code", code)
    }

    fun accountStop(id: String) = plain("accountStop") { put("id", id) }

    fun accountLeave(id: String) = plain("accountLeave") { put("id", id) }

    /** How the tools stand. With `look`, newer versions are looked for. */
    fun tools(look: Boolean) = plain("tools") { put("look", look) }

    /** `id` is `claude` or `codex` here: the programs that run the models. */
    fun installTool(id: String) = plain("installTool") { put("id", id) }

    fun updateTool(id: String) = plain("updateTool") { put("id", id) }

    fun stopInstalling() = plain("stopInstalling")

    fun settings() = plain("settings")

    /** Without an amount there is no limit. */
    fun setLimit(amount: Double?) = plain("setLimit") { amount?.let { put("limitUsd", it) } }

    fun setDayLimit(amount: Double?) = plain("setDayLimit") { amount?.let { put("limitUsd", it) } }

    fun endSession(id: String) = plain("endSession") { put("id", id) }

    /** The link printed when the server started stops entering. */
    fun endLink() = plain("endLink")

    fun people() = plain("people")

    /** What the person asking divides with who lives with them. */
    fun shares() = plain("shares")

    fun setShare(
        share: String,
        on: Boolean,
    ) = plain("setShare") {
        put("share", share)
        put("on", on)
    }

    /** With `places` and `endsAt`, a link for that many people. */
    fun invite(
        label: String,
        role: String,
        places: Int? = null,
        endsAt: Long? = null,
    ) = plain("invite") {
        put("label", label)
        put("role", role)
        places?.let { put("places", it) }
        endsAt?.let { put("endsAt", it) }
    }

    // Written field by field: the server takes none as understood.
    fun putRole(named: NamedRole) =
        plain("putRole") {
            putJsonObject("named") {
                put("id", named.id)
                put("name", named.name)
                put("role", named.role)
                put("answers", named.answers)
                named.bots?.let { bots -> putJsonArray("bots") { bots.forEach { add(it) } } }
            }
        }

    fun removeRole(id: String) = plain("removeRole") { put("id", id) }

    fun inviteLink(id: String) = plain("inviteLink") { put("id", id) }

    fun removeInvite(id: String) = plain("removeInvite") { put("id", id) }

    fun setRole(
        id: String,
        role: String,
        roleId: String? = null,
    ) = plain("setRole") {
        put("id", id)
        put("role", role)
        roleId?.let { put("roleId", it) }
    }

    fun removePerson(id: String) = plain("removePerson") { put("id", id) }

    fun removeVoice() = plain("voiceRemove")

    /** The name of who asks. */
    fun rename(name: String) = plain("rename") { put("name", name) }
}

/**
 * The whole of a bot, as the server holds it. It goes back as it came, with only what was changed, so
 * that what these pages do not show is not lost.
 */
object BotCommands {
    fun profile(agentId: String) = plain("profile") { put("agentId", agentId) }

    fun updateAgent(
        agentId: String,
        profile: JsonObject,
    ) = plain("updateAgent") {
        put("agentId", agentId)
        put("profile", profile)
    }

    fun removeAgent(agentId: String) = plain("removeAgent") { put("agentId", agentId) }

    /** What retiring a bot would leave to another. */
    fun retiring(agentId: String) = plain("retiring") { put("agentId", agentId) }

    /** Without an heir its routines are turned off. */
    fun retire(
        agentId: String,
        heir: String?,
    ) = plain("retire") {
        put("agentId", agentId)
        heir?.let { put("heir", it) }
    }

    fun unretire(agentId: String) = plain("unretire") { put("agentId", agentId) }

    /** How the assistant talks with the person who asks. */
    fun persona() = plain("persona")

    fun setPersona(persona: JsonObject) = plain("setPersona") { put("persona", persona) }

    fun skills() = plain("skills")

    /** Also asked for what it says would go along with a copy. */
    fun botFile(
        agentIds: List<String>,
        skills: Boolean = true,
        tasks: Boolean = true,
    ) = plain("botFile") {
        putJsonArray("agentIds") { agentIds.forEach { add(it) } }
        put("skills", skills)
        put("tasks", tasks)
    }

    /** What the files the person chose would bring, with nothing of it kept yet. */
    fun readBots(files: List<BotSource>) = plain("readBots") { put("files", sources(files)) }

    /** `chosen` counts over the bots first and then the skills of nobody; `agentId` is of the first bot. */
    fun acceptBots(
        files: List<BotSource>,
        chosen: List<Int>,
        agentId: String,
    ) = plain("acceptBots") {
        put("files", sources(files))
        putJsonArray("chosen") { chosen.forEach { add(it) } }
        put("agentId", agentId)
    }

    private fun sources(files: List<BotSource>) = Wire.encodeToJsonElement(ListSerializer(BotSource.serializer()), files)

    fun duplicateBot(
        agentId: String,
        newId: String,
        skills: Boolean,
        tasks: Boolean,
    ) = plain("duplicateBot") {
        put("agentId", agentId)
        put("newId", newId)
        put("skills", skills)
        put("tasks", tasks)
    }
}

@Serializable
data class SkillLine(
    val id: String,
    val name: String = "",
    val about: String = "",
    val icon: String = "sparkle",
    val color: String = "blue",
)

@Serializable
data class SkillsOverview(
    val skills: List<SkillLine> = emptyList(),
)

/** The file of the bots asked for, named after the first, and how much goes with a copy. */
@Serializable
data class BotDownload(
    val skills: Int = 0,
    val tasks: Int = 0,
    val name: String = "",
    val text: String = "",
)

@Serializable
data class Heir(
    val agentId: String,
)

@Serializable
data class Retiring(
    val heirs: List<Heir> = emptyList(),
    val routines: Int = 0,
)

/** The folders that keep conversations. */
object FolderCommands {
    fun put(
        projectId: String,
        id: String,
        name: String,
    ) = plain("putFolder") {
        put("projectId", projectId)
        put("id", id)
        put("name", name)
    }

    fun remove(id: String) = plain("removeFolder") { put("id", id) }

    /** Without a folder the conversation is out of every one. */
    fun move(
        conversationId: String,
        folderId: String?,
    ) = plain("moveConversation") {
        put("conversationId", conversationId)
        folderId?.let { put("folderId", it) }
    }
}
