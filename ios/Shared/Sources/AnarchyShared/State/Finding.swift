// The search of what was said, and what a bot is usually asked.
import Foundation

private let searchPatience = Duration.seconds(10)

extension Session {
    /// What was said that holds these words, in one project or in all of them. Nothing when no answer came.
    public func search(_ text: String, projectId: String?) async -> [SearchFound]? {
        await ask(.search(text, projectId: projectId), within: searchPatience)?.read([SearchFound].self, at: "found")
    }

    /// What the person always asks the bot of a conversation.
    public func usual(_ conversationId: String) async -> [String] {
        await told(Command.usual(conversationId), "usual").0 ?? [String]()
    }
}
