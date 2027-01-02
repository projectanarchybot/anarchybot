// What the pages opened from the apps ask of the server, each under the name its answer is kept by.
package anarchy.shared.state

import anarchy.shared.contract.BotCommands
import anarchy.shared.contract.BotPageCommands
import anarchy.shared.contract.Commands
import anarchy.shared.contract.NoticeCommands
import anarchy.shared.contract.PageCommands
import anarchy.shared.contract.ReportCommands
import anarchy.shared.contract.SettingsCommands
import anarchy.shared.contract.StoreCommands

object PageQuestions {
    val lists = Question("itemLists", "itemLists", PageCommands.itemLists())
    val phoneNotices = Question("phoneNotices", "phoneNotices", NoticeCommands.kept())

    /** Every thing of a list of the person, or of a ready one by its kind. */
    fun things(
        kind: String,
        list: String? = null,
    ) = Question("things:$kind:${list.orEmpty()}", "items", paged = true) { Commands.items(it, kind = kind, list = list) }

    fun changes(
        kind: String,
        list: String,
    ) = Question("changes:$kind:$list", "itemChanges", PageCommands.itemChanges(kind, list))

    fun money(month: String) = Question("money:$month", "money", Commands.money(month))

    /** What of a kind still waits. */
    fun waiting(kind: String) = Question("open:$kind", "items", paged = true) { Commands.items(it, kind = kind, done = false) }

    /** The things whose words have `text`. */
    fun found(text: String) = Question("found", "items", paged = true) { Commands.items(it, text = text) }

    fun facts(archived: Boolean) = Question("facts:$archived", "facts", paged = true) { PageCommands.facts(it, archived) }

    val memory = Question("memory", "memory", PageCommands.memory())
    val findings = Question("findings", "findings", PageCommands.memoryFindings())
    val documentFiles = Question("documentFiles", "documentFiles", PageCommands.documentFiles())

    /** The latest pages of the diary. */
    fun diary(from: String) = Question("diary", "items", paged = true) { Commands.items(it, kind = "diary", from = from) }

    val files = Question("fileList", "fileList", PageCommands.files())

    fun foundFiles(search: String) = Question("foundFiles", "fileList", PageCommands.files(search))

    fun fileChanges(fileId: String) = Question("fileChanges:$fileId", "fileChanges", PageCommands.fileChanges(fileId))

    val mailAccounts = Question("mailAccounts", "mailAccounts", PageCommands.mailAccounts())
    val inbox = Question("mail", "mail", PageCommands.mailList())
    val mailDrafts = Question("mailDrafts", "mailDrafts", Commands.mailDrafts())
    val mailAwaited = Question("mailAwaited", "mailAwaited", PageCommands.mailAwaited())
    val answerReports = Question("answerReports", "answerReports", ReportCommands.reports())

    fun mailMessage(id: String) = Question("mailMessage:$id", "mailMessage", PageCommands.mailMessage(id))

    val routines = Question("routines", "routines", Commands.routines())
    val waits = Question("waits", "waits", PageCommands.waits())
    val flows = Question("flows", "flows", PageCommands.flows())
    val automations = Question("automations", "automations", Commands.automations())

    fun usage(
        month: String,
        offset: Int,
    ) = Question("usage:$month", "usage", SettingsCommands.usage(month, offset))

    val accountLimits = Question("accountLimits", "accountLimits", Commands.accountLimits())
    val settings = Question("settings", "settings", SettingsCommands.settings())
    val people = Question("people", "people", SettingsCommands.people())

    fun profile(agentId: String) = Question("profile:$agentId", "profile", BotCommands.profile(agentId))

    val readyBots = Question("readyBots", "readyBots", StoreCommands.readyBots())

    val persona = Question("persona", "persona", BotCommands.persona())
    val skills = Question("skills", "skills", BotCommands.skills())

    val shares = Question("shares", "shares", SettingsCommands.shares())

    fun trust(agentId: String) = Question("trust:$agentId", "trust", BotPageCommands.trust(agentId))

    fun botPeople(agentId: String) = Question("botPeople:$agentId", "botPeople", BotPageCommands.botPeople(agentId))

    fun deeds(agentId: String?) = Question("deeds:${agentId.orEmpty()}", "deeds", BotPageCommands.deeds(agentId))

    fun madeBy(agentId: String) = Question("madeBy:$agentId", "made", BotPageCommands.madeBy(agentId))

    fun retiring(agentId: String) = Question("retiring:$agentId", "retiring", BotCommands.retiring(agentId))
}
