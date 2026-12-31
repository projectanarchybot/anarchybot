// What is kept on the device, so that what was seen opens at once and without the internet.

public struct Kept: Sendable {
    public var workspace: Workspace?
    public var home: Home?
    public var conversations: [Conversation]

    public init(workspace: Workspace? = nil, home: Home? = nil, conversations: [Conversation] = []) {
        self.workspace = workspace
        self.home = home
        self.conversations = conversations
    }
}

@TeamActor
public protocol Store: Outbox {
    func load() -> Kept
    func keep(_ workspace: Workspace)
    func keep(_ home: Home)
    func keep(_ conversation: Conversation)
    /// What a page read, as text, under the name of its question.
    func keep(_ name: String, _ json: String)
    func kept(_ name: String) -> String?
    /// Whatever conversation is not among these is taken off the device.
    func keepOnly(_ conversationIds: Set<String>)
    func erase()
}
