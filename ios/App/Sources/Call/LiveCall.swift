// One call with a bot on this device. One at a time, as the web keeps one in a tab.
import AnarchyShared
import Foundation
import Observation

/// Where a call comes from.
enum CallFrom {
    case new
    /// A bot calls, and the person has not said yet.
    case ring(String)
    /// The one that is on another device, brought here.
    case elsewhere(String, since: Int64)
}

@MainActor @Observable
final class LiveCall {
    let conversationId: String
    let agentId: String
    private(set) var talk = Talk()
    /// When it began, once the server was reached.
    private(set) var since: Int64?
    private(set) var ringing: Bool
    /// Set aside by the system, for a call of the telephone.
    private(set) var held = false
    /// Whether its screen is put away, to look at something else.
    var minimized = false
    /// Whether the camera is being shown to the bot.
    private(set) var showing = false
    /// Times the connection came back: what the server kept of the camera went with it.
    private(set) var returned = 0

    private let session: Session
    private let from: CallFrom
    private let language: String
    private let system: CallSystem
    private var audio: CallAudio?
    private var line: CallLine?
    private var over = false
    /// Told that it is over, and whether it could not be made.
    private let finished: (_ failed: Bool) -> Void

    init(
        _ session: Session, conversationId: String, agentId: String, from: CallFrom, language: String,
        system: CallSystem, finished: @escaping (_ failed: Bool) -> Void
    ) {
        self.session = session
        self.conversationId = conversationId
        self.agentId = agentId
        self.from = from
        self.language = language
        self.system = system
        self.finished = finished
        if case .ring = from { ringing = true } else { ringing = false }
    }

    var ringId: String? {
        if case .ring(let id) = from { id } else { nil }
    }

    /// Begins it: a ring waits for the person, and opens no microphone before.
    func begin(name: String) {
        if ringing {
            system.ringing(self, name: name)
        } else {
            system.started(self, name: name)
            connect()
        }
    }

    /// The person takes the call that rings, from a screen of the app. The microphone was allowed.
    func answer() {
        system.answer()
    }

    /// It is taken, here or on the screen of the system.
    func answered() {
        guard ringing else { return }
        ringing = false
        minimized = false
        connect()
    }

    /// Ends it, or says "not now" to one that rings.
    func hangUp() {
        if ringing, let ringId {
            let session = session
            Task { @TeamActor in session.decline(ringId) }
        }
        system.hungUp()
        end()
    }

    func mute() {
        muted(!talk.muted)
        system.mute(talk.muted)
    }

    func muted(_ on: Bool) {
        guard on != talk.muted else { return }
        talk.mute()
        audio?.mute(on)
    }

    func hold(_ on: Bool) {
        held = on
        audio?.hold(on)
    }

    /// The system gave the sound to the call, or took it back.
    func sound(_ on: Bool) {
        if on { audio?.start() } else { audio?.stop() }
    }

    /// How loud the bot, or else the microphone, is now.
    func level(speaking: Bool) -> Float {
        audio?.level(speaking: speaking) ?? 0
    }

    /// Starts or stops showing the camera. A picture with nothing in it says that it stopped.
    func show(_ on: Bool) {
        guard on != showing else { return }
        showing = on
        if !on { picture(Data()) }
        system.showing(on)
    }

    func picture(_ jpeg: Data) {
        // One taken just before it was stopped is not sent after it.
        guard let line, showing || jpeg.isEmpty else { return }
        Task { @TeamActor in line.picture(jpeg) }
    }

    /// The card of a request is on the screen, so a yes said may answer it.
    func cardShown(_ approvalId: String) {
        guard let line else { return }
        Task { @TeamActor in line.cardShown(approvalId) }
    }

    /// Ringing ends by itself when the server stops: taken elsewhere, or too late.
    func follow(_ phone: Phone) {
        if ringing, phone.ringing?.id != ringId {
            system.ended()
            end()
        }
    }

    private func connect() {
        let audio = CallAudio(
            heard: { [weak self] piece in Task { @MainActor [weak self] in self?.heard(piece) } },
            silenced: { [weak self] level in Task { @MainActor [weak self] in self?.talk.took(level) } },
            told: { [weak self] news in Task { @MainActor [weak self] in self?.played(news) } })
        self.audio = audio
        let command: Command
        let known: String?
        switch from {
        case .new: (command, known) = (.callStart(conversationId, language: language), nil)
        case .ring(let id): (command, known) = (.callAnswer(id, language: language), nil)
        case .elsewhere(let id, _): (command, known) = (.callTake(id, language: language), id)
        }
        let session = session
        Task {
            let line = await CallLine(session, speaker: audio)
            // Hung up before there was a line.
            if over { return }
            self.line = line
            await line.begin(command, known: known)
            for await event in line.events { take(event) }
        }
    }

    private func take(_ event: CallEvent) {
        switch event {
        case .made:
            if case .elsewhere(_, let before) = from { since = before } else { since = now() }
        case .refused:
            system.ended()
            end(failed: true)
        case .news(let news): talk.take(news)
        case .fell: talk.fall()
        case .returned: returned += 1
        case .over:
            system.ended()
            end()
        }
    }

    private func heard(_ piece: Data) {
        guard let line else { return }
        Task { @TeamActor in line.heard(piece) }
    }

    private func played(_ news: Playing.News) {
        if !news.done { talk.playing = news.sentence }
        guard let line else { return }
        Task { @TeamActor in line.played(news) }
    }

    private func end(failed: Bool = false) {
        guard !over else { return }
        over = true
        ringing = false
        showing = false
        audio?.stop()
        if let line { Task { @TeamActor in line.leave() } }
        finished(failed)
    }
}
