// What the pages opened from the apps ask of the server, apart from what every screen asks (Commands.swift).

/// Every command of these pages.
let pageCommandsSent = [
    "items", "saveItem", "moveItem", "startItem", "finishItem", "removeItem", "boardLine", "lineUp", "agenda",
    "calendars", "addCalendar", "removeCalendar", "refreshCalendars", "putEvent", "money", "routines",
    "itemLists", "itemChanges", "undoItem", "changeList", "putRoutine", "runRoutine", "removeRoutine", "newCallAddress",
    "waits", "cancelWait", "writeFrom", "flows",
    "facts", "memory", "memoryFindings", "documentFiles", "removeMemoryNote", "confirmFact", "restoreFact", "pinFact",
    "correctFact", "automations", "setAutomation", "putAutomation", "removeAutomation", "automationPast",
    "automationRuns", "undoRun", "testAutomation", "putFlow", "acceptFlow", "removeFlow", "runFlow", "answerProposal",
    "answerImports", "answerFinding", "importMemory", "revealItemField", "answerCopyAsk",
    "files", "putFileFolder", "removeFileFolder", "moveFile", "fileChanges", "undoCell", "restoreText",
    "mailAccounts", "addMailAccount", "removeMailAccount", "refreshMail", "mailList", "mailMessage", "mailDrafts",
    "putMailDraft", "removeMailDraft", "sendMailDraft", "sortMail", "undoMailSort", "unsubscribeMail", "mailAwaited",
]

/// A command with what is given, leaving out what is not there.
private func plain(_ type: String, _ fields: [String: Value?] = [:]) -> Command {
    Command(type: type, fields: fields.compactMapValues { $0 })
}

private func texts(_ values: [String]) -> Value {
    .list(values.map(Value.text))
}

extension Command {
    static func items(
        page: Int, stage: String? = nil, from: String? = nil, to: String? = nil, done: Bool? = nil,
        doneSince: Int64? = nil, kind: String? = nil, list: String? = nil,
        text: String? = nil
    ) -> Command {
        plain(
            "items",
            [
                "stage": stage.map(Value.text), "from": from.map(Value.text), "to": to.map(Value.text),
                "done": done.map(Value.flag), "doneSince": doneSince.map(Value.number), "kind": kind.map(Value.text),
                "list": list.map(Value.text), "text": text.map(Value.text), "page": .number(Int64(page)),
            ])
    }

    /// The answer to whether the routines go on while the person is away.
    public static func keepRoutines(_ keep: Bool) -> Command {
        plain("keepRoutines", ["keep": .flag(keep)])
    }

    /// `item` has what changes of it, and the version it was read at, 0 for a new one.
    public static func saveItem(_ item: [String: Value]) -> Command {
        plain("saveItem", ["item": .object(item)])
    }

    public static func moveItem(_ id: String, to stage: String, before: String? = nil) -> Command {
        plain("moveItem", ["id": .text(id), "stage": .text(stage), "before": before.map(Value.text)])
    }

    public static func startItem(_ id: String) -> Command {
        plain("startItem", ["id": .text(id)])
    }

    /// Which dose of a medicine, `HH:MM`, when it is one.
    public static func finishItem(_ id: String, done: Bool, at: String? = nil) -> Command {
        plain("finishItem", ["id": .text(id), "done": .flag(done), "at": at.map(Value.text)])
    }

    public static func removeItem(_ id: String) -> Command {
        plain("removeItem", ["id": .text(id)])
    }

    /// What a month spent, `YYYY-MM`.
    public static func money(month: String) -> Command {
        plain("money", ["month": .text(month)])
    }

    public static func answerCopyAsk(_ id: String, yes: Bool) -> Command {
        plain("answerCopyAsk", ["id": .text(id), "yes": .flag(yes)])
    }

    public static func routines() -> Command {
        plain("routines")
    }

    /// `routine` is what `planOf` gives.
    public static func putRoutine(_ routine: Value) -> Command {
        plain("putRoutine", ["routine": routine])
    }

    public static func runRoutine(_ id: String) -> Command {
        plain("runRoutine", ["id": .text(id)])
    }

    public static func removeRoutine(_ id: String) -> Command {
        plain("removeRoutine", ["id": .text(id)])
    }

    /// A new address to call a routine at, told once.
    static func newCallAddress(_ id: String) -> Command {
        plain("newCallAddress", ["id": .text(id)])
    }

    static func waits() -> Command {
        plain("waits")
    }

    public static func cancelWait(_ id: String) -> Command {
        plain("cancelWait", ["id": .text(id)])
    }

    /// `what` is `routine` or `automation`: a sentence that fills the form, and changes nothing.
    static func writeFrom(_ what: String, _ sentence: String) -> Command {
        plain("writeFrom", ["what": .text(what), "sentence": .text(sentence)])
    }

    static func flows() -> Command {
        plain("flows")
    }

    static func itemLists() -> Command {
        plain("itemLists")
    }

    /// What changed lately in a list, or in one of the ready ones by its kind.
    static func itemChanges(kind: String, list: String) -> Command {
        plain("itemChanges", ["kind": .text(kind), "list": .text(list)])
    }

    public static func undoItem(_ id: String) -> Command {
        plain("undoItem", ["id": .text(id)])
    }

    /// Renames a list, shares it or not, or takes it away.
    public static func changeList(
        _ list: String, to: String? = nil, everybody: Bool? = nil, remove: Bool = false
    ) -> Command {
        plain(
            "changeList",
            [
                "list": .text(list), "to": to.map(Value.text), "everybody": everybody.map(Value.flag),
                "remove": remove ? true : nil,
            ])
    }

    static func boardLine() -> Command {
        plain("boardLine")
    }

    public static func lineUp(_ projectId: String, _ ids: [String]) -> Command {
        plain("lineUp", ["projectId": .text(projectId), "ids": texts(ids)])
    }

    static func agenda(from: String, to: String) -> Command {
        plain("agenda", ["from": .text(from), "to": .text(to)])
    }

    static func calendars() -> Command {
        plain("calendars")
    }

    public static func addCalendar(_ calendar: [String: Value]) -> Command {
        plain("addCalendar", ["calendar": .object(calendar)])
    }

    public static func removeCalendar(_ id: String) -> Command {
        plain("removeCalendar", ["id": .text(id)])
    }

    public static func refreshCalendars() -> Command {
        plain("refreshCalendars")
    }

    public static func putEvent(_ event: [String: Value]) -> Command {
        plain("putEvent", ["event": .object(event)])
    }

    /// Takes an event out of its calendar.
    public static func takeOut(_ eventId: String) -> Command {
        putEvent(["id": .text(eventId), "remove": .flag(true)])
    }

    static func facts(page: Int, archived: Bool) -> Command {
        plain("facts", ["archived": .flag(archived), "page": .number(Int64(page))])
    }

    static func memory() -> Command {
        plain("memory")
    }

    static func memoryFindings() -> Command {
        plain("memoryFindings")
    }

    static func documentFiles() -> Command {
        plain("documentFiles")
    }

    /// Forgets a sentence, which `restoreFact` brings back.
    public static func removeMemoryNote(_ id: String) -> Command {
        plain("removeMemoryNote", ["id": .text(id)])
    }

    public static func confirmFact(_ id: String) -> Command {
        plain("confirmFact", ["id": .text(id)])
    }

    public static func restoreFact(_ id: String) -> Command {
        plain("restoreFact", ["id": .text(id)])
    }

    public static func pinFact(_ id: String, _ pinned: Bool) -> Command {
        plain("pinFact", ["id": .text(id), "pinned": .flag(pinned)])
    }

    public static func correctFact(_ id: String, text: String, subject: String) -> Command {
        plain("correctFact", ["id": .text(id), "text": .text(text), "subject": .text(subject)])
    }

    public static func answerProposal(_ id: String, keep: Bool, everyone: Bool = false) -> Command {
        plain("answerProposal", ["id": .text(id), "keep": .flag(keep), "everyone": .flag(everyone)])
    }

    public static func answerImports(keep: Bool) -> Command {
        plain("answerImports", ["keep": .flag(keep)])
    }

    public static func answerFinding(_ id: String, _ verdict: String) -> Command {
        plain("answerFinding", ["id": .text(id), "verdict": .text(verdict)])
    }

    static func importMemory(_ text: String) -> Command {
        plain("importMemory", ["text": .text(text)])
    }

    static func revealItemField(_ id: String, _ field: String) -> Command {
        plain("revealItemField", ["id": .text(id), "field": .text(field)])
    }

    public static func automations() -> Command {
        plain("automations")
    }

    public static func setAutomation(_ id: String, on: Bool) -> Command {
        plain("setAutomation", ["id": .text(id), "on": .flag(on)])
    }

    /// `automation` is what `plan(of:)` gives.
    public static func putAutomation(_ automation: Value) -> Command {
        plain("putAutomation", ["automation": automation])
    }

    public static func removeAutomation(_ id: String) -> Command {
        plain("removeAutomation", ["id": .text(id)])
    }

    static func automationPast(_ automation: Value) -> Command {
        plain("automationPast", ["automation": automation])
    }

    static func automationRuns(_ id: String) -> Command {
        plain("automationRuns", ["id": .text(id)])
    }

    static func undoRun(_ id: String, run: Int64) -> Command {
        plain("undoRun", ["id": .text(id), "run": .number(run)])
    }

    static func testAutomation(_ automation: Value, conversationId: String) -> Command {
        plain("testAutomation", ["automation": automation, "conversationId": .text(conversationId)])
    }

    public static func putFlow(_ id: String, name: String, steps: Value, onFail: Value? = nil) -> Command {
        plain("putFlow", ["id": .text(id), "name": .text(name), "steps": steps, "onFail": onFail])
    }

    public static func acceptFlow(_ id: String) -> Command {
        plain("acceptFlow", ["id": .text(id)])
    }

    public static func removeFlow(_ id: String) -> Command {
        plain("removeFlow", ["id": .text(id)])
    }

    /// Runs it with what is asked, in a conversation made for it.
    static func runFlow(_ id: String, conversationId: String, messageId: String, text: String) -> Command {
        plain(
            "runFlow",
            ["id": .text(id), "conversationId": .text(conversationId), "message": messageOf(messageId, text)])
    }

    public static func files(search: String? = nil) -> Command {
        plain("files", ["search": search.map(Value.text)])
    }

    public static func putFileFolder(_ id: String, name: String, parent: String? = nil) -> Command {
        plain("putFileFolder", ["id": .text(id), "name": .text(name), "parent": parent.map(Value.text)])
    }

    public static func removeFileFolder(_ id: String) -> Command {
        plain("removeFileFolder", ["id": .text(id)])
    }

    /// Into a folder of the person, or out of any with none.
    public static func moveFile(_ fileId: String, to folderId: String?) -> Command {
        plain("moveFile", ["fileId": .text(fileId), "folderId": folderId.map(Value.text)])
    }

    static func fileChanges(_ fileId: String) -> Command {
        plain("fileChanges", ["fileId": .text(fileId)])
    }

    /// Takes back the last cell written in a sheet.
    public static func undoCell(_ fileId: String, comma: Bool) -> Command {
        plain("undoCell", ["fileId": .text(fileId), "comma": .flag(comma)])
    }

    /// A text as it was before the change `seq`, or as it arrived with 0.
    public static func restoreText(_ fileId: String, seq: Int64) -> Command {
        plain("restoreText", ["fileId": .text(fileId), "seq": .number(seq)])
    }

    static func mailAccounts() -> Command {
        plain("mailAccounts")
    }

    public static func addMailAccount(_ address: String, password: String) -> Command {
        plain("addMailAccount", ["account": .object(["address": .text(address), "password": .text(password)])])
    }

    public static func removeMailAccount(_ id: String) -> Command {
        plain("removeMailAccount", ["id": .text(id)])
    }

    public static func refreshMail() -> Command {
        plain("refreshMail")
    }

    static func mailList() -> Command {
        plain("mailList")
    }

    static func mailMessage(_ id: String) -> Command {
        plain("mailMessage", ["id": .text(id)])
    }

    static func mailDrafts() -> Command {
        plain("mailDrafts")
    }

    static func mailAwaited() -> Command {
        plain("mailAwaited")
    }

    /// `draft` has what changes of it; a new one has no id.
    public static func putMailDraft(_ draft: [String: Value]) -> Command {
        plain("putMailDraft", ["draft": .object(draft)])
    }

    public static func removeMailDraft(_ id: String) -> Command {
        plain("removeMailDraft", ["id": .text(id)])
    }

    /// Only by the press of the person. `changedAt` says which text they saw.
    public static func sendMailDraft(_ id: String, changedAt: Int64, chaseDays: Int? = nil) -> Command {
        plain(
            "sendMailDraft",
            ["id": .text(id), "changedAt": .number(changedAt), "chaseDays": chaseDays.map { .number(Int64($0)) }])
    }

    /// `to` is `archive` or the name of a folder.
    public static func sortMail(_ id: String, to: String) -> Command {
        plain("sortMail", ["ids": texts([id]), "to": .text(to)])
    }

    public static func undoMailSort() -> Command {
        plain("undoMailSort")
    }

    public static func unsubscribeMail(_ id: String) -> Command {
        plain("unsubscribeMail", ["id": .text(id)])
    }
}
