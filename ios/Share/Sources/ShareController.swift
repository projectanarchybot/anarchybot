// What the system opens when something is shared to the app: it reads what came, shows what can be done with it
// and sends it. What does not get to the server waits on the device for the app.
import AnarchyShared
import SwiftUI
import UIKit
import UniformTypeIdentifiers

/// How long the word that it was sent stays before the sheet leaves.
private let saidFor = Duration.seconds(1)

@objc(ShareController)
final class ShareController: UIViewController {
    private let model = ShareModel()

    override func viewDidLoad() {
        super.viewDidLoad()
        let leave = { [weak self] () -> Void in self?.extensionContext?.completeRequest(returningItems: nil) }
        let screen = UIHostingController(rootView: ShareRoot(model: model, leave: leave))
        addChild(screen)
        screen.view.frame = view.bounds
        screen.view.autoresizingMask = [.flexibleWidth, .flexibleHeight]
        view.addSubview(screen.view)
        screen.didMove(toParent: self)
        let items = extensionContext?.inputItems as? [NSExtensionItem] ?? []
        Task { await model.read(items) }
    }
}

@MainActor @Observable
private final class ShareModel {
    let server = Keeper.kept()
    let snapshot = shelf?.snapshot
    private let parcelId = newId()
    var came = Came()
    var reading = true
    var busy = false
    var ended = ""
    var locked = lockedForShare && canLock()

    var language: String { snapshot?.language ?? Locale.preferredLanguages.first ?? "en" }

    /// Nothing is sent but for who was looking at this same server.
    var team: TeamState? {
        guard let server, let snapshot, snapshot.server == server.key else { return nil }
        return snapshot.team
    }

    func read(_ items: [NSExtensionItem]) async {
        defer { reading = false }
        shelf?.sweep(now: Date())
        var texts: [String] = []
        var count = 0
        for item in items {
            texts.append(item.attributedTitle?.string ?? "")
            texts.append(item.attributedContentText?.string ?? "")
            for provider in item.attachments ?? [] {
                if let type = fileType(provider) {
                    if count == mostSharedFiles {
                        came.refused = "full"
                        break
                    }
                    await copy(provider, type, at: count)
                    count = came.files.count
                } else if provider.hasItemConformingToTypeIdentifier(UTType.url.identifier) {
                    texts.append(await address(of: provider))
                } else if provider.hasItemConformingToTypeIdentifier(UTType.plainText.identifier) {
                    texts.append(await text(of: provider))
                }
            }
        }
        came.text = sharedText(texts)
    }

    /// The type a provider gives a file in, when it gives a file and not only words or an address.
    private func fileType(_ provider: NSItemProvider) -> String? {
        let of = { (type: UTType) in provider.hasItemConformingToTypeIdentifier(type.identifier) }
        let named = provider.suggestedName != nil && of(.data) && !of(.url)
        guard of(.fileURL) || of(.image) || of(.movie) || named || (of(.data) && !of(.url) && !of(.plainText)) else {
            return nil
        }
        return provider.registeredTypeIdentifiers.first { UTType($0)?.conforms(to: .data) == true }
            ?? UTType.data.identifier
    }

    private func copy(_ provider: NSItemProvider, _ type: String, at: Int) async {
        guard let folder = try? shelf?.room(for: parcelId, at: at) else {
            came.refused = "missing"
            return
        }
        let (name, bytes, refused): (String, Int64, String?) = await withCheckedContinuation { done in
            _ = provider.loadFileRepresentation(forTypeIdentifier: type) { @Sendable given, _ in
                done.resume(returning: kept(given, in: folder))
            }
        }
        if let refused {
            came.refused = refused
        } else {
            came.files.append(Came.File(id: at, name: name, bytes: bytes))
        }
    }

    private func address(of provider: NSItemProvider) async -> String {
        await withCheckedContinuation { done in
            _ = provider.loadObject(ofClass: URL.self) { @Sendable url, _ in
                done.resume(returning: url?.absoluteString ?? "")
            }
        }
    }

    private func text(of provider: NSItemProvider) async -> String {
        await withCheckedContinuation { done in
            _ = provider.loadObject(ofClass: String.self) { @Sendable text, _ in done.resume(returning: text ?? "") }
        }
    }

    /// Whether the sheet may leave by itself.
    func send(_ choice: ShareChoice, _ target: ShareTarget?, _ note: String) async -> Bool {
        guard let shelf, let server, let team else { return false }
        busy = true
        var parcel = Parcel(server: server.key, person: team.me, choice: choice, text: came.text)
        // The files were copied under this id before the choice was made.
        parcel.id = parcelId
        parcel.note = note
        parcel.files = came.files.map(\.name)
        parcel.aim(target, helper: team.bots.first?.id)
        shelf.keep(parcel)
        let door = Door(device: deviceName)
        let delivery = await delivered(parcel, by: door, to: server, from: shelf, language: language)
        let said = AnarchyShared.words(for: language)
        switch delivery {
        case .sent:
            ended = pageWords(for: language).shelf_sent
        case .waits:
            ended = said.app_shareWaits
        case .refused(let reason):
            ended = said.unsent_said(said.refusal[reason] ?? reason)
        }
        if delivery != .waits { shelf.drop(parcel) }
        return delivery == .sent
    }

    /// Given up before it was pressed: what was copied goes.
    func giveUp() {
        if !busy { shelf?.drop(parcel: parcelId) }
    }
}

/// The copy of a file another app lends only while it is asked, or why it was left out.
private func kept(_ given: URL?, in folder: URL) -> (String, Int64, String?) {
    guard let given, let size = try? given.resourceValues(forKeys: [.fileSizeKey]).fileSize else {
        return ("", 0, "missing")
    }
    if Int64(size) > largestSharedFile { return ("", 0, "tooBig") }
    let name = safeName(given.lastPathComponent)
    guard (try? FileManager.default.copyItem(at: given, to: folder.appending(path: name))) != nil else {
        return ("", 0, "missing")
    }
    return (name, Int64(size), nil)
}

@TeamActor
private func delivered(_ parcel: Parcel, by door: Door, to server: Server, from shelf: Shelf, language: String)
    async -> Delivery
{
    let session = Session(door: door, server: server, store: Unkept(), zone: TimeZone.current.identifier)
    session.start()
    let delivery = await session.deliver(
        parcel, from: shelf, AnarchyShared.words(for: language), pageWords(for: language))
    session.stop()
    return delivery
}

private struct ShareRoot: View {
    let model: ShareModel
    let leave: () -> Void

    var body: some View {
        let words = AnarchyShared.words(for: model.language)
        Group {
            if model.locked {
                closed(words)
            } else if let team = model.team, !model.reading {
                ShareView(
                    team: team, came: model.came, busy: model.busy, ended: model.ended, send: send, close: close)
            } else if model.reading {
                ProgressView()
            } else {
                signedOut(words)
            }
        }
        .frame(maxWidth: .infinity, maxHeight: .infinity)
        .background(Tint.panel)
        .foregroundStyle(Tint.ink)
        .environment(\.words, words)
        .environment(\.pages, pageWords(for: model.language))
        .environment(\.locale, Locale(identifier: model.language))
    }

    private func closed(_ words: any Words) -> some View {
        VStack(spacing: 20) {
            Title(words.app_lockTitle, size: Letters.s18)
            PillButton(text: words.app_lock, fill: .strong) { unlock(words) }
            PillButton(text: words.cancel, fill: .quiet, action: close)
        }
        .padding(32)
        .task { unlock(words) }
    }

    private func signedOut(_ words: any Words) -> some View {
        VStack(spacing: 20) {
            Text(words.app_shareSignIn).letters().multilineTextAlignment(.center)
            PillButton(text: words.cancel, action: close)
        }
        .padding(32)
    }

    private func unlock(_ words: any Words) {
        askWhoHolds(words.app_lockTitle) { model.locked = false }
    }

    private func send(_ choice: ShareChoice, _ target: ShareTarget?, _ note: String) {
        Task {
            guard await model.send(choice, target, note) else { return }
            try? await Task.sleep(for: saidFor)
            leave()
        }
    }

    private func close() {
        model.giveUp()
        leave()
    }
}
