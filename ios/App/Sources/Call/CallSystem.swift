// The call as the system holds it (CallKit): its own screen over the lock, the button of the headphones and
// a call of the telephone that arrives meanwhile. The system gives the sound to the call and takes it back.
import AVFAudio
import CallKit
import UIKit

@MainActor
final class CallSystem: NSObject {
    private let provider: CXProvider
    private let controller = CXCallController()
    private var id: UUID?
    private weak var call: LiveCall?
    /// While the camera is shown, the telephone is held away from the ear.
    private var held = false

    override init() {
        let configuration = CXProviderConfiguration()
        configuration.supportsVideo = false
        configuration.maximumCallGroups = 1
        configuration.maximumCallsPerCallGroup = 1
        configuration.supportedHandleTypes = [.generic]
        // Who talked with which bot is not for the list of the telephone.
        configuration.includesCallsInRecents = false
        provider = CXProvider(configuration: configuration)
        super.init()
        provider.setDelegate(self, queue: nil)
        NotificationCenter.default.addObserver(
            self, selector: #selector(routed), name: AVAudioSession.routeChangeNotification, object: nil)
    }

    /// The person calls a bot, or brings here the call of another device.
    func started(_ call: LiveCall, name: String) {
        let uuid = take(call)
        let action = CXStartCallAction(call: uuid, handle: CXHandle(type: .generic, value: name))
        request(action) { [weak self] in
            // A system that does not hold it leaves the sound to the app.
            self?.sound()
        }
    }

    /// A bot calls: the system rings, over the lock too.
    func ringing(_ call: LiveCall, name: String) {
        let uuid = take(call)
        #if !targetEnvironment(simulator)
            provider.reportNewIncomingCall(with: uuid, update: update(name)) { @Sendable _ in }
        #endif
    }

    func answer() {
        guard let id else { return }
        request(CXAnswerCallAction(call: id)) { [weak self] in
            self?.call?.answered()
            self?.sound()
        }
    }

    func mute(_ on: Bool) {
        guard let id else { return }
        request(CXSetMutedCallAction(call: id, muted: on)) {}
    }

    /// Showing the camera, the voice goes to the loudspeaker where it would go to the ear.
    func showing(_ on: Bool) {
        held = on
        let session = AVAudioSession.sharedInstance()
        if !on {
            try? session.overrideOutputAudioPort(.none)
        } else if session.currentRoute.outputs.contains(where: { $0.portType == .builtInReceiver }) {
            try? session.overrideOutputAudioPort(.speaker)
        }
    }

    /// Ended from a screen of the app.
    func hungUp() {
        guard let id else { return }
        request(CXEndCallAction(call: id)) {}
        forget()
    }

    /// Ended by the server, or taken to another device.
    func ended() {
        guard let id else { return }
        provider.reportCall(with: id, endedAt: nil, reason: .remoteEnded)
        forget()
    }

    private func take(_ call: LiveCall) -> UUID {
        let uuid = UUID()
        id = uuid
        self.call = call
        try? AVAudioSession.sharedInstance().setCategory(.playAndRecord, mode: .voiceChat)
        return uuid
    }

    private func forget() {
        id = nil
        if held { showing(false) }
        UIDevice.current.isProximityMonitoringEnabled = false
    }

    private func update(_ name: String) -> CXCallUpdate {
        let update = CXCallUpdate()
        update.remoteHandle = CXHandle(type: .generic, value: name)
        update.localizedCallerName = name
        update.hasVideo = false
        update.supportsHolding = true
        update.supportsDTMF = false
        update.supportsGrouping = false
        update.supportsUngrouping = false
        return update
    }

    private func request(_ action: CXCallAction, refused: @escaping @MainActor @Sendable () -> Void) {
        // A simulator has no telephone to hold a call: it takes one and ends it seconds later. There the app holds
        // its own, as where the system refuses.
        #if targetEnvironment(simulator)
            Task { refused() }
        #else
            controller.request(CXTransaction(action: action)) { @Sendable error in
                guard error != nil else { return }
                Task { @MainActor in refused() }
            }
        #endif
    }

    private func sound() {
        try? AVAudioSession.sharedInstance().setActive(true)
        call?.sound(true)
    }

    /// By the ear, the screen goes out when the telephone is there.
    @objc private nonisolated func routed() {
        Task { @MainActor in
            guard id != nil else { return }
            let outputs = AVAudioSession.sharedInstance().currentRoute.outputs
            UIDevice.current.isProximityMonitoringEnabled = outputs.contains { $0.portType == .builtInReceiver }
        }
    }
}

/// The system calls on the main thread, as asked for with no queue.
extension CallSystem: @preconcurrency CXProviderDelegate {
    func providerDidReset(_: CXProvider) {
        call?.hangUp()
    }

    func provider(_ provider: CXProvider, perform action: CXStartCallAction) {
        action.fulfill()
        provider.reportCall(with: action.callUUID, updated: update(action.handle.value))
        // A bot takes the call at once: the system counts its time from here.
        provider.reportOutgoingCall(with: action.callUUID, connectedAt: nil)
    }

    func provider(_: CXProvider, perform action: CXAnswerCallAction) {
        call?.answered()
        action.fulfill()
    }

    func provider(_: CXProvider, perform action: CXEndCallAction) {
        // One the app itself ended is no longer known here.
        if action.callUUID == id {
            id = nil
            call?.hangUp()
        }
        action.fulfill()
    }

    func provider(_: CXProvider, perform action: CXSetMutedCallAction) {
        call?.muted(action.isMuted)
        action.fulfill()
    }

    func provider(_: CXProvider, perform action: CXSetHeldCallAction) {
        call?.hold(action.isOnHold)
        action.fulfill()
    }

    func provider(_: CXProvider, didActivate _: AVAudioSession) {
        call?.sound(true)
    }

    func provider(_: CXProvider, didDeactivate _: AVAudioSession) {
        call?.sound(false)
    }
}
