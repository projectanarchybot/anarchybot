// A store that lasts as long as the test.
import AnarchyShared

@TeamActor
final class Memory: Store {
    private var held: [Command] = []

    func load() -> Kept { Kept() }
    func keep(_: Workspace) {}
    func keep(_: Home) {}
    func keep(_: Conversation) {}
    func keepOnly(_: Set<String>) {}
    func erase() { held = [] }
    func waiting() -> [Command] { held }

    func hold(_ command: Command) {
        if !held.contains(where: { $0.messageId == command.messageId }) { held.append(command) }
    }

    func release(_ command: Command) {
        held.removeAll { $0.messageId == command.messageId }
    }
}
