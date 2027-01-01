// The calls with a bot: what the server tells of them and what is asked about them, as
// web/src/lib/protocol.ts declares it.

public struct Ringing: Codable, Sendable, Equatable, Identifiable {
    public var id: String
    public var agentId: String
    public var conversationId: String
}

/// The call a person is on, in whatever device.
public struct Ongoing: Codable, Sendable, Equatable, Identifiable {
    public var id: String
    public var agentId: String
    public var conversationId: String
    @Lenient public var since: Int64 = 0
    /// The device it is on is a phone.
    @Lenient public var phone: Bool = false
}

/// The calls of whoever the app is: one that rings for them, and the one they are on anywhere.
public struct Phone: Codable, Sendable, Equatable {
    public var ringing: Ringing?
    public var ongoing: Ongoing?

    public init(ringing: Ringing? = nil, ongoing: Ongoing? = nil) {
        self.ringing = ringing
        self.ongoing = ongoing
    }
}

/// What the server says of a call. What each kind of news has not is left empty.
public struct CallNews: Codable, Sendable, Equatable {
    public var callId: String
    public var news: String
    public var state: String?
    @Lenient public var number: Int = 0
    @Lenient public var text: String = ""
    @Lenient public var markdown: String = ""
    @Lenient public var minutes: Int = 0

    public init(
        callId: String, news: String, state: String? = nil, number: Int = 0, text: String = "",
        markdown: String = "", minutes: Int = 0
    ) {
        self.callId = callId
        self.news = news
        self.state = state
        self.number = number
        self.text = text
        self.markdown = markdown
        self.minutes = minutes
    }
}

/// The news of a call the app reads, held against `talking.rs`.
let callNewsRead = ["state", "heard", "sentence", "shown", "hush", "endingSoon", "moved", "ended"]

let callCommandsSent = [
    "callStart", "callAnswer", "callDecline", "callTake", "callBack", "callHangUp", "callPlayed", "callCardShown",
]

/// The first byte of a binary frame: what the microphone takes, what the bot says and what the camera sees.
let microphoneFrame: UInt8 = 1
let speechFrame: UInt8 = 2
let pictureFrame: UInt8 = 3

extension Command {
    /// What says how to take a call here: in which language, and that this is a phone.
    private static func here(_ type: String, _ key: String, _ value: String, _ language: String) -> Command {
        let spoken = language.hasPrefix("pt") ? "pt" : "en"
        return Command(type: type, fields: [key: .text(value), "language": .text(spoken), "phone": .flag(true)])
    }

    public static func callStart(_ conversationId: String, language: String) -> Command {
        here("callStart", "conversationId", conversationId, language)
    }

    public static func callAnswer(_ ringId: String, language: String) -> Command {
        here("callAnswer", "ringId", ringId, language)
    }

    /// Brings here the call that is on another device.
    public static func callTake(_ callId: String, language: String) -> Command {
        here("callTake", "callId", callId, language)
    }

    static func callDecline(_ ringId: String) -> Command {
        Command(type: "callDecline", fields: ["ringId": .text(ringId)])
    }

    private static func of(_ type: String, _ callId: String, _ more: [String: Value] = [:]) -> Command {
        Command(type: type, fields: more.merging(["callId": .text(callId)]) { _, ours in ours })
    }

    /// The line of this app's call came back.
    static func callBack(_ callId: String) -> Command { of("callBack", callId) }

    static func callHangUp(_ callId: String) -> Command { of("callHangUp", callId) }

    /// The latest sentence that began to sound, and whether all the sound has played.
    static func callPlayed(_ callId: String, sentence: Int, done: Bool) -> Command {
        of("callPlayed", callId, ["sentence": .number(Int64(sentence)), "done": .flag(done)])
    }

    static func callCardShown(_ callId: String, approvalId: String) -> Command {
        of("callCardShown", callId, ["approvalId": .text(approvalId)])
    }
}
