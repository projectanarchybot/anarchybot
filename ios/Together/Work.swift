// The work that goes on, as the system shows it out of the app: what it is of, and the button that stops it.
// There is no push without an account of Apple, so it is told only while the app may run, and says since
// when once it may not.
import ActivityKit
import AnarchyShared
import AppIntents

struct Work: ActivityAttributes {
    typealias ContentState = Going

    let conversation: String
    let server: String
    let person: String
    let language: String
}

struct StopIntent: LiveActivityIntent {
    static let title: LocalizedStringResource = "app_stopIt"
    static let isDiscoverable = false
    static let authenticationPolicy = IntentAuthenticationPolicy.requiresAuthentication

    @Parameter(title: "app_server") var server: String
    @Parameter(title: "app_server") var person: String
    @Parameter(title: "app_server") var conversation: String
    @Parameter(title: "app_server") var agent: String

    init() {}

    init(server: String, person: String, conversation: String, agent: String) {
        self.server = server
        self.person = person
        self.conversation = conversation
        self.agent = agent
    }

    func perform() async throws -> some IntentResult {
        // Of one server and one person: after leaving, or entering another, it says nothing.
        guard Keeper.kept()?.key == server, shelf?.snapshot?.team.me == person else { return .result() }
        let (conversation, agent) = (conversation, agent)
        await withServer { looks in _ = await looks.halt(conversation, agentId: agent) }
        return .result()
    }
}
