// The e-mail of the person, as its page reads it (crates/server: the mail accounts, messages and drafts).

public struct MailAccount: Codable, Sendable, Equatable, Identifiable {
    public var id: String
    @Lenient public var name: String = ""
    @Lenient public var address: String = ""
    public var error: String?
}

public struct MailContact: Codable, Sendable, Equatable {
    @Lenient public var name: String = ""
    @Lenient public var address: String = ""
}

extension MailContact: Absent {
    public static var absent: MailContact { MailContact() }
}

/// One message of a list. `unsubscribe`: its list can be left with one press.
public struct MailHead: Codable, Sendable, Equatable, Identifiable {
    public var id: String
    @Lenient public var accountId: String = ""
    @Lenient public var from: MailContact = MailContact()
    @Lenient public var subject: String = ""
    @Lenient public var at: Int64 = 0
    @Lenient public var seen: Bool = false
    @Lenient public var newsletter: Bool = false
    @Lenient public var unsubscribe: Bool = false
}

/// `failed` names the accounts that did not answer.
public struct MailList: Codable, Sendable, Equatable {
    @Lenient public var messages: [MailHead] = []
    @Lenient public var failed: [String] = []
}

/// A file that came with a message.
public struct MailFile: Codable, Sendable, Equatable {
    @Lenient public var name: String = ""
    @Lenient public var bytes: Int64 = 0
}

/// The text is plain; nothing it links to is ever fetched. `cut`: it goes on.
public struct MailMessage: Codable, Sendable, Equatable, Identifiable {
    public var id: String
    @Lenient public var from: MailContact = MailContact()
    @Lenient public var subject: String = ""
    @Lenient public var at: Int64 = 0
    @Lenient public var text: String = ""
    @Lenient public var cut: Bool = false
    @Lenient public var files: [MailFile] = []
}

/// A message being written. It goes to no server before the person sends it.
public struct MailDraft: Codable, Sendable, Equatable, Identifiable {
    public var id: String
    @Lenient public var accountId: String = ""
    @Lenient public var to: [String] = []
    @Lenient public var subject: String = ""
    @Lenient public var text: String = ""
    public var inReplyTo: String?
    /// The id of the message it answers.
    public var answers: String?
    /// The bot that wrote it, and the conversation where it did.
    public var agentId: String?
    public var conversationId: String?
    @Lenient public var changedAt: Int64 = 0
}

/// A message sent that nobody answered yet.
public struct MailAwaited: Codable, Sendable, Equatable {
    public var accountId: String
    public var messageId: String
    @Lenient public var recipient: String = ""
    public var name: String?
    @Lenient public var subject: String = ""
    @Lenient public var sentAt: Int64 = 0
}
