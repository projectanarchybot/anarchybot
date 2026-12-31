// What a call of this app says, as far as it is shown. The same steps as web/src/calls/session.svelte.ts.

/// A muted microphone this loud, for this many pieces, is somebody speaking.
private let speaking: Float = 0.15
private let speakingPieces = 6

public struct Sentence: Sendable, Equatable {
    public var number: Int
    public var text: String
}

public struct Talk: Sendable, Equatable {
    /// `calling`, `listening`, `thinking`, `speaking`, `asking` or `onHold`.
    public var state = "calling"
    /// What the person says, or said last.
    public var said = ""
    /// What of the answer is for reading, as markdown.
    public var shown = ""
    /// The minutes left, once the call is about to end by itself.
    public var endingSoon: Int?
    public var sentences: [Sentence] = []
    /// The number of the sentence that sounds.
    public var playing = 0
    public private(set) var muted = false
    /// The person spoke while muted, which is told once for each time.
    public private(set) var unheard = false
    private var loud = 0

    public init() {}

    /// The sentence that sounds, and the one that comes after it.
    public var current: Sentence? { sentences.first { $0.number == playing } }
    public var next: Sentence? { sentences.first { $0.number > playing } }

    public mutating func take(_ news: CallNews) {
        switch news.news {
        case "state": state = news.state ?? state
        case "heard": said = news.text
        case "sentence":
            sentences.removeAll { $0.number < playing }
            sentences.append(Sentence(number: news.number, text: news.text))
        case "shown": shown = news.markdown
        case "hush": hush()
        case "endingSoon": endingSoon = news.minutes
        default: break
        }
    }

    /// What was to be said after what sounds is not to be heard any more.
    private mutating func hush() {
        sentences.removeAll { $0.number > playing }
    }

    /// The line fell: the call waits for it.
    public mutating func fall() {
        hush()
        state = "onHold"
    }

    public mutating func mute() {
        muted.toggle()
        unheard = false
        loud = 0
    }

    /// How loud a piece of the muted microphone was.
    public mutating func took(_ level: Float) {
        loud = level > speaking ? loud + 1 : 0
        if loud == speakingPieces { unheard = true }
    }
}
