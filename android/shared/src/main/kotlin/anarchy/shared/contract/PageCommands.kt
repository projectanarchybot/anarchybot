// What the pages opened from the apps ask of the server, apart from what every screen asks
// (Commands.kt). The names are those of `Command` in crates/server/src/wire.rs, which a test holds
// this against.
package anarchy.shared.contract

import kotlinx.serialization.json.JsonArray
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.put

/** Every command of these pages. */
internal val PAGE_COMMANDS =
    listOf("startMenu", "itemLists", "itemChanges", "undoItem", "changeList") +
        listOf("facts", "memory", "memoryFindings", "documentFiles", "removeMemoryNote", "confirmFact", "pinFact") +
        listOf("correctFact", "restoreFact", "answerProposal", "answerImports", "answerFinding", "importMemory", "revealItemField") +
        listOf("files", "putFileFolder", "removeFileFolder", "moveFile", "fileChanges", "undoCell", "restoreText") +
        listOf("mailAccounts", "addMailAccount", "removeMailAccount", "refreshMail", "mailList", "mailMessage", "mailDrafts") +
        listOf("putMailDraft", "removeMailDraft", "sendMailDraft", "sortMail", "undoMailSort", "unsubscribeMail", "mailAwaited") +
        listOf("routines", "putRoutine", "runRoutine", "removeRoutine", "newCallAddress", "waits", "cancelWait", "writeFrom")
            .plus(listOf("persona", "setPersona", "skills", "botFile", "duplicateBot", "putRole", "removeRole"))
            .plus(listOf("automations", "putAutomation", "setAutomation", "removeAutomation", "testAutomation"))
            .plus(listOf("flows", "putFlow", "acceptFlow", "removeFlow", "runFlow", "stopFlow"))
            .plus(listOf("usage", "accountLimits", "useAccount", "settings", "setLimit", "setDayLimit", "endSession", "endLink"))
            .plus(listOf("people", "invite", "inviteLink", "removeInvite", "setRole", "removePerson", "rename"))
            .plus(listOf("profile", "updateAgent", "removeAgent", "pause", "retiring", "retire", "unretire"))
            .plus(listOf("putFolder", "removeFolder", "moveConversation", "voiceRemove"))
            .plus(listOf("trust", "setTrust", "appTools", "botPeople", "setBotPeople", "deeds", "undoDeed", "madeBy"))
            .plus(listOf("readBots", "acceptBots", "shares", "setShare", "automationPast", "automationRuns", "undoRun"))

/** Of a flow, what the server alone says. */
private val FLOW_TOLD = setOf("projectId", "paused")

object PageCommands {
    /** The menu the person already had, kept by the server before it is moved. */
    fun startMenu(keys: List<String>) = plain("startMenu") { put("keys", texts(keys)) }

    /** How many of each kind, and of each list of the person, there are and still wait. */
    fun itemLists() = plain("itemLists")

    /** What changed lately in a list, or in one of the ready ones by its kind. */
    fun itemChanges(
        kind: String,
        list: String,
    ) = plain("itemChanges") {
        put("kind", kind)
        put("list", list)
    }

    fun undoItem(id: String) = plain("undoItem") { put("id", id) }

    /** Renames a list, shares it or not, or takes it away. */
    fun changeList(
        list: String,
        to: String? = null,
        everybody: Boolean? = null,
        remove: Boolean = false,
    ) = plain("changeList") {
        put("list", list)
        to?.let { put("to", it) }
        everybody?.let { put("everybody", it) }
        if (remove) put("remove", true)
    }

    /** A page of the sentences known of the person, or of the archive. */
    fun facts(
        page: Int,
        archived: Boolean,
    ) = plain("facts") {
        put("archived", archived)
        put("page", page)
    }

    fun memory() = plain("memory")

    fun memoryFindings() = plain("memoryFindings")

    fun documentFiles() = plain("documentFiles")

    fun removeMemoryNote(id: String) = plain("removeMemoryNote") { put("id", id) }

    fun confirmFact(id: String) = plain("confirmFact") { put("id", id) }

    fun restoreFact(id: String) = plain("restoreFact") { put("id", id) }

    fun pinFact(
        id: String,
        pinned: Boolean,
    ) = plain("pinFact") {
        put("id", id)
        put("pinned", pinned)
    }

    fun correctFact(
        id: String,
        text: String,
        subject: String,
    ) = plain("correctFact") {
        put("id", id)
        put("text", text)
        put("subject", subject)
    }

    fun answerProposal(
        id: String,
        keep: Boolean,
        everyone: Boolean = false,
    ) = plain("answerProposal") {
        put("id", id)
        put("keep", keep)
        put("everyone", everyone)
    }

    /** Keeps, or lets go, all that was brought from elsewhere and still waits. */
    fun answerImports(keep: Boolean) = plain("answerImports") { put("keep", keep) }

    fun answerFinding(
        id: String,
        verdict: String,
    ) = plain("answerFinding") {
        put("id", id)
        put("verdict", verdict)
    }

    /** Text another assistant knew, to be reviewed sentence by sentence. */
    fun importMemory(text: String) = plain("importMemory") { put("text", text) }

    fun revealItemField(
        id: String,
        field: String,
    ) = plain("revealItemField") {
        put("id", id)
        put("field", field)
    }

    fun files(search: String? = null) = plain("files") { search?.let { put("search", it) } }

    fun putFileFolder(
        id: String,
        name: String,
        parent: String? = null,
    ) = plain("putFileFolder") {
        put("id", id)
        put("name", name)
        parent?.let { put("parent", it) }
    }

    fun removeFileFolder(id: String) = plain("removeFileFolder") { put("id", id) }

    /** Into a folder of the person, or out of any with none. */
    fun moveFile(
        fileId: String,
        folderId: String?,
    ) = plain("moveFile") {
        put("fileId", fileId)
        folderId?.let { put("folderId", it) }
    }

    fun fileChanges(fileId: String) = plain("fileChanges") { put("fileId", fileId) }

    /** Takes back the last cell written in a sheet. */
    fun undoCell(
        fileId: String,
        comma: Boolean,
    ) = plain("undoCell") {
        put("fileId", fileId)
        put("comma", comma)
    }

    /** A text as it was before the change `seq`, or as it arrived with 0. */
    fun restoreText(
        fileId: String,
        seq: Long,
    ) = plain("restoreText") {
        put("fileId", fileId)
        put("seq", seq)
    }

    fun mailAccounts() = plain("mailAccounts")

    fun addMailAccount(account: JsonObject) = plain("addMailAccount") { put("account", account) }

    fun removeMailAccount(id: String) = plain("removeMailAccount") { put("id", id) }

    fun refreshMail() = plain("refreshMail")

    fun mailList() = plain("mailList")

    fun mailMessage(id: String) = plain("mailMessage") { put("id", id) }

    fun mailAwaited() = plain("mailAwaited")

    /** `draft` has what changes of it; a new one has no id. */
    fun putMailDraft(draft: JsonObject) = plain("putMailDraft") { put("draft", draft) }

    fun removeMailDraft(id: String) = plain("removeMailDraft") { put("id", id) }

    /** `to` is `archive` or the name of a folder. */
    fun sortMail(
        id: String,
        to: String,
    ) = plain("sortMail") {
        put("ids", texts(listOf(id)))
        put("to", to)
    }

    fun undoMailSort() = plain("undoMailSort")

    fun unsubscribeMail(id: String) = plain("unsubscribeMail") { put("id", id) }

    fun putRoutine(routine: JsonObject) = plain("putRoutine") { put("routine", routine) }

    fun removeRoutine(id: String) = plain("removeRoutine") { put("id", id) }

    /** A new address to call a routine at, told once. */
    fun newCallAddress(id: String) = plain("newCallAddress") { put("id", id) }

    fun waits() = plain("waits")

    fun flows() = plain("flows")

    fun putFlow(
        flow: Flow,
        steps: JsonArray,
    ) = plain("putFlow") {
        putRest(flow.rest, FLOW_TOLD)
        put("id", flow.id)
        put("name", flow.name)
        put("steps", steps)
        flow.onFail?.let { put("onFail", it) }
    }

    fun acceptFlow(id: String) = plain("acceptFlow") { put("id", id) }

    fun removeFlow(id: String) = plain("removeFlow") { put("id", id) }

    fun stopFlow(runId: String) = plain("stopFlow") { put("runId", runId) }

    /** Runs it with what is asked, in a conversation made for it. */
    fun runFlow(
        id: String,
        conversationId: String,
        messageId: String,
        text: String,
    ) = plain("runFlow") {
        put("id", id)
        put("conversationId", conversationId)
        put("message", written(messageId, text, false))
    }

    fun putAutomation(automation: JsonObject) = plain("putAutomation") { put("automation", automation) }

    fun removeAutomation(id: String) = plain("removeAutomation") { put("id", id) }

    /** What this plan would have done with what already happened. Spends nothing. */
    fun automationPast(automation: JsonObject) = plain("automationPast") { put("automation", automation) }

    /** The runs of an automation that ended, with what each did. */
    fun automationRuns(id: String) = plain("automationRuns") { put("id", id) }

    /** Takes one run back, once, and is answered with what stayed. */
    fun undoRun(
        id: String,
        run: Long,
    ) = plain("undoRun") {
        put("id", id)
        put("run", run)
    }

    /** Says in a conversation made for it what it would do, changing nothing. */
    fun testAutomation(
        automation: JsonObject,
        conversationId: String,
    ) = plain("testAutomation") {
        put("automation", automation)
        put("conversationId", conversationId)
    }

    fun cancelWait(id: String) = plain("cancelWait") { put("id", id) }

    /** `what` is `routine` or `automation`: a sentence that fills the form, and changes nothing. */
    fun writeFrom(
        what: String,
        sentence: String,
    ) = plain("writeFrom") {
        put("what", what)
        put("sentence", sentence)
    }
}
