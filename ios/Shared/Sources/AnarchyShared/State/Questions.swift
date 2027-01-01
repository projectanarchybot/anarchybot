// What the pages ask of the server, each under the name its answer is kept by, so that a page opens at once
// and without network with what was last seen of it.
import Foundation

/// What was written that the answer about the things shows.
private let thingWrites: Set = ["saveItem", "moveItem", "startItem", "finishItem", "removeItem", "putEvent"]

public struct Question<Answer: Codable & Sendable>: Sendable {
    public let name: String
    /// Where the answer comes in the reply.
    let field: String
    /// The writes the answer shows.
    let shows: Set<String>
    let command: @Sendable (Int) -> Command
    /// The answer with one more page put to those before, and whether there is more to ask.
    let more: (@Sendable (Answer?, Answer) -> (Answer, Bool))?

    init(
        _ name: String, field: String, shows: Set<String> = [],
        more: (@Sendable (Answer?, Answer) -> (Answer, Bool))? = nil, command: @escaping @Sendable (Int) -> Command
    ) {
        self.name = name
        self.field = field
        self.shows = shows
        self.more = more
        self.command = command
    }
}

private func paged(_ name: String, _ command: @escaping @Sendable (Int) -> Command) -> Question<[Item]> {
    Question(
        name, field: "items", shows: thingWrites,
        more: { before, page in ((before ?? []) + page, page.count == pageOfThings) }, command: command)
}

public enum Questions {
    /// The cards of one column. Those of done only since `since`.
    public static func cards(_ stage: String, since: Int64? = nil) -> Question<[Item]> {
        paged("cards:\(stage)") { .items(page: $0, stage: stage, doneSince: since) }
    }

    /// What is left to do on `day`.
    public static func today(_ day: String) -> Question<[Item]> {
        paged("today") { .items(page: $0, from: day, to: day, done: false) }
    }

    public static func days(_ from: String, _ to: String) -> Question<Agenda> {
        Question("agenda:\(from):\(to)", field: "agenda", shows: thingWrites) { _ in .agenda(from: from, to: to) }
    }

    public static var calendars: Question<[LinkedCalendar]> {
        Question("calendars", field: "calendars") { _ in .calendars() }
    }

    public static var lists: Question<[KindCount]> {
        Question("itemLists", field: "itemLists", shows: thingWrites.union(["changeList"])) { _ in .itemLists() }
    }

    /// Every thing of a list of the person, or of a ready one by its kind.
    public static func things(_ kind: String, list: String? = nil) -> Question<[Item]> {
        paged("things:\(kind):\(list ?? "")") { .items(page: $0, kind: kind, list: list) }
    }

    /// What of a kind still waits.
    public static func waiting(_ kind: String) -> Question<[Item]> {
        paged("open:\(kind)") { .items(page: $0, done: false, kind: kind) }
    }

    /// The things whose words have `text`.
    public static func found(_ text: String) -> Question<[Item]> {
        paged("found") { .items(page: $0, text: text) }
    }

    public static func changes(_ kind: String, _ list: String) -> Question<[ListChange]> {
        Question("changes:\(kind):\(list)", field: "itemChanges", shows: thingWrites.union(["undoItem"])) { _ in
            .itemChanges(kind: kind, list: list)
        }
    }

    public static func money(_ month: String) -> Question<MoneyOfMonth> {
        Question("money:\(month)", field: "money", shows: thingWrites) { _ in .money(month: month) }
    }

    /// What is kept about the person, or what was forgotten.
    public static func facts(_ archived: Bool) -> Question<[Fact]> {
        Question(
            "facts:\(archived)", field: "facts",
            shows: ["removeMemoryNote", "restoreFact", "confirmFact", "pinFact", "correctFact"],
            more: { before, page in ((before ?? []) + page, page.count == pageOfThings) },
            command: { .facts(page: $0, archived: archived) })
    }

    public static var memory: Question<MemoryOverview> {
        Question("memory", field: "memory", shows: ["answerProposal", "answerImports"]) { _ in .memory() }
    }

    public static var findings: Question<Findings> {
        Question("findings", field: "findings", shows: ["answerFinding"]) { _ in .memoryFindings() }
    }

    public static var documentFiles: Question<[KeptFile]> {
        Question("documentFiles", field: "documentFiles", shows: thingWrites) { _ in .documentFiles() }
    }

    /// The latest pages of the diary.
    public static func diary(_ from: String) -> Question<[Item]> {
        paged("diary") { .items(page: $0, from: from, kind: "diary") }
    }

    public static var automations: Question<Listed<Automation>> {
        Question("automations", field: "automations", shows: ["setAutomation", "putAutomation", "removeAutomation"]) {
            _ in .automations()
        }
    }

    public static var routines: Question<Listed<Routine>> {
        Question("routines", field: "routines", shows: ["putRoutine", "removeRoutine"]) { _ in .routines() }
    }

    public static var waits: Question<[Wait]> {
        Question("waits", field: "waits", shows: ["cancelWait"]) { _ in .waits() }
    }

    public static var flows: Question<[SavedFlow]> {
        Question("flows", field: "flows", shows: ["putFlow", "acceptFlow", "removeFlow"]) { _ in .flows() }
    }

    /// Whether a report of an answer also reaches who makes the app.
    public static var reportsOnward: Question<Bool> {
        Question("reportsOnward", field: "reportsOnward") { _ in Commands.reportsOnward() }
    }

    private static let fileWrites: Set = [
        "putFileFolder", "removeFileFolder", "moveFile", "undoCell", "restoreText",
    ]

    public static var files: Question<FileList> {
        Question("fileList", field: "fileList", shows: fileWrites) { _ in .files() }
    }

    public static func foundFiles(_ search: String) -> Question<FileList> {
        Question("foundFiles", field: "fileList", shows: fileWrites) { _ in .files(search: search) }
    }

    public static func fileChanges(_ fileId: String) -> Question<[ShelfChange]> {
        Question("fileChanges:\(fileId)", field: "fileChanges", shows: ["undoCell", "restoreText"]) { _ in
            .fileChanges(fileId)
        }
    }

    public static var mailAccounts: Question<[MailAccount]> {
        Question("mailAccounts", field: "mailAccounts", shows: ["refreshMail", "removeMailAccount"]) { _ in
            .mailAccounts()
        }
    }

    public static var inbox: Question<MailList> {
        Question("mail", field: "mail", shows: ["sortMail", "undoMailSort", "unsubscribeMail"]) { _ in .mailList() }
    }

    public static var mailDrafts: Question<[MailDraft]> {
        Question("mailDrafts", field: "mailDrafts", shows: ["removeMailDraft"]) { _ in .mailDrafts() }
    }

    public static var mailAwaited: Question<[MailAwaited]> {
        Question("mailAwaited", field: "mailAwaited") { _ in .mailAwaited() }
    }

    public static func mailMessage(_ id: String) -> Question<MailMessage> {
        Question("mailMessage:\(id)", field: "mailMessage") { _ in .mailMessage(id) }
    }

    /// The cards that begin one after the other, the next first.
    public static var line: Question<[String]> {
        Question("boardLine", field: "boardLine", shows: ["lineUp"]) { _ in .boardLine() }
    }
}

/// An answer as it is kept: what it says, and the text it is compared and kept by.
struct Answered: Sendable, Equatable {
    let text: String
    let value: any Sendable

    static func == (left: Answered, right: Answered) -> Bool {
        left.text == right.text
    }
}

extension Question {
    func answered(_ value: Answer) -> Answered? {
        let encoder = JSONEncoder()
        encoder.outputFormatting = .sortedKeys
        guard let data = try? encoder.encode(value) else { return nil }
        return Answered(text: String(decoding: data, as: UTF8.self), value: value)
    }

    func kept(_ text: String) -> Answered? {
        (try? JSONDecoder().decode(Answer.self, from: Data(text.utf8))).map { Answered(text: text, value: $0) }
    }
}
