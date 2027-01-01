// One call as the server holds it, seen from this device: how it is asked for and let go, what is told
// of its sound and how it outlives a fall of the link. As web/src/calls/session.svelte.ts.
import Foundation

/// A call whose line does not come back in this long is over, as in the web and in the server.
private let longestFall = Duration.seconds(120)

public enum CallEvent: Sendable, Equatable {
    /// The server holds it here.
    case made
    case refused
    case news(CallNews)
    case fell
    case returned
    /// Ended, taken to another device or given up: nothing more is to be done here.
    case over
}

/// The speaker of this device, as far as the line cares. What is asked of it keeps its order.
public protocol Sounding: Sendable {
    func mark(_ sentence: Int)
    func play(_ samples: Data)
    func hush()
}

@TeamActor
public final class CallLine {
    private let session: Session
    private let speaker: any Sounding
    private let told: AsyncStream<CallEvent>.Continuation
    /// What happens to the call, in the order it did. It ends when the line is left.
    public nonisolated let events: AsyncStream<CallEvent>
    private var id: String?
    /// The server ended it or it went to another device, so there is nothing to hang up.
    private var closed = false
    /// Let go of here, maybe before the server had answered.
    private var left = false
    private var fallen: Task<Void, Never>?

    public init(_ session: Session, speaker: any Sounding) {
        self.session = session
        self.speaker = speaker
        (events, told) = AsyncStream.makeStream(of: CallEvent.self)
    }

    /// Asks for the call by `command`, which makes it or, where it is `known`, takes one that already is.
    public func begin(_ command: Command, known: String? = nil) {
        session.call = self
        id = known
        session.say(command) { [self] reply in
            let taken = reply.error == nil ? known ?? reply.read(String.self, at: "callId") : nil
            guard let taken else {
                closed = true
                told.yield(.refused)
                return
            }
            id = taken
            told.yield(.made)
            // Hung up while the server was being reached.
            if left { session.say(.callHangUp(taken)) }
        }
    }

    func news(_ news: CallNews) {
        if let id, news.callId != id { return }
        switch news.news {
        case "sentence": speaker.mark(news.number)
        case "hush": speaker.hush()
        default: break
        }
        told.yield(.news(news))
        // Taken to another device, it is over for this one, and goes on for the other.
        if news.news == "ended" || news.news == "moved" {
            closed = true
            told.yield(.over)
        }
    }

    func sound(_ samples: Data) {
        guard !closed else { return }
        var from = samples.startIndex
        while from < samples.endIndex {
            let to = samples.index(from, offsetBy: spokenPiece, limitedBy: samples.endIndex) ?? samples.endIndex
            speaker.play(Data(samples[from..<to]))
            from = to
        }
    }

    /// The server keeps a call whose line fell, for whoever asks for it again, for a while.
    func linked(_ link: LinkState) {
        switch link {
        case .online:
            guard fallen != nil else { return }
            fallen?.cancel()
            fallen = nil
            guard let id else { return }
            session.say(.callBack(id)) { [self] reply in
                if reply.error == nil {
                    told.yield(.returned)
                } else {
                    closed = true
                    told.yield(.over)
                }
            }
        case .signedOut, .appTooOld, .serverTooOld:
            told.yield(.over)
        case .connecting, .offline:
            guard fallen == nil else { return }
            told.yield(.fell)
            speaker.hush()
            fallen = Task { [told] in
                guard (try? await Task.sleep(for: longestFall)) != nil else { return }
                told.yield(.over)
            }
        }
    }

    /// What the microphone takes, while there is a call to take it.
    public func heard(_ samples: Data) {
        guard id != nil, !closed, !left else { return }
        session.microphone(samples)
    }

    /// What the camera sees, while there is a call to see it. Nothing says the showing ended.
    public func picture(_ jpeg: Data) {
        guard id != nil, !closed, !left else { return }
        session.picture(jpeg)
    }

    /// The latest sentence that began to sound, or that all the sound has played.
    public func played(_ news: Playing.News) {
        guard let id, !closed, !left else { return }
        session.say(.callPlayed(id, sentence: news.sentence, done: news.done))
    }

    /// The card of a request is on the screen, so a yes said may answer it.
    public func cardShown(_ approvalId: String) {
        guard let id else { return }
        session.say(.callCardShown(id, approvalId: approvalId))
    }

    /// Lets it go: the server is told, unless it was the server that ended it.
    public func leave() {
        if session.call === self { session.call = nil }
        if !left, !closed, let id { session.say(.callHangUp(id)) }
        left = true
        fallen?.cancel()
        fallen = nil
        speaker.hush()
        told.finish()
    }
}
