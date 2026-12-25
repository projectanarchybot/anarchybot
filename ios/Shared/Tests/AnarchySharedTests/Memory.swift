// A store that lasts as long as the test.
import AnarchyShared

@TeamActor
final class Memory: Store {
    private var held: [Command] = []
    private var pages: [String: String] = [:]

    func load() -> Kept { Kept() }
    func keep(_: Workspace) {}
    func keep(_: Home) {}
    func keep(_: Conversation) {}
    func keep(_ name: String, _ json: String) { pages[name] = json }
    func kept(_ name: String) -> String? { pages[name] }
    func keepOnly(_: Set<String>) {}
    func erase() { (held, pages) = ([], [:]) }
    func waiting() -> [Command] { held }

    func hold(_ command: Command) {
        if !held.contains(where: { $0.key == command.key }) { held.append(command) }
    }

    func release(_ command: Command) {
        held.removeAll { $0.key == command.key }
    }
}
