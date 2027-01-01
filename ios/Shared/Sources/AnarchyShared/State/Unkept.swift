// A store that keeps nothing, for a session open only to do one thing, as the widgets do.

@TeamActor
public final class Unkept: Store {
    private var held: [Command] = []

    public nonisolated init() {}

    public func load() -> Kept { Kept() }
    public func keep(_: Workspace) {}
    public func keep(_: Home) {}
    public func keep(_: Conversation) {}
    public func keep(_: String, _: String) {}
    public func kept(_: String) -> String? { nil }
    public func keepOnly(_: Set<String>) {}
    public func erase() { held = [] }
    public func waiting() -> [Command] { held }

    public func hold(_ command: Command) {
        if !held.contains(where: { $0.key == command.key }) { held.append(command) }
    }

    public func release(_ command: Command) {
        held.removeAll { $0.key == command.key }
    }
}
