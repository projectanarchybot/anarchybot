// Choosing what to attach. Only the camera asks a permission, and only when it is chosen.
import AVFoundation
import AnarchyShared
import PhotosUI
import SwiftUI
import UIKit
import UniformTypeIdentifiers

/// A file of the person, copied where the app may read it while it is sent, never whole in memory.
struct Attached: Sendable {
    static let folder = URL.temporaryDirectory.appending(path: "attached", directoryHint: .isDirectory)

    var name: String
    var file: URL

    init(copying source: URL, as name: String? = nil) throws {
        let own = Self.folder.appending(path: newId(), directoryHint: .isDirectory)
        try FileManager.default.createDirectory(at: own, withIntermediateDirectories: true)
        self.name = name ?? source.lastPathComponent
        file = own.appending(path: self.name)
        try FileManager.default.copyItem(at: source, to: file)
    }

    init(photo: Data) throws {
        let taken = URL.temporaryDirectory.appending(path: "foto-\(now()).jpg")
        try photo.write(to: taken)
        defer { try? FileManager.default.removeItem(at: taken) }
        try self.init(copying: taken)
    }
}

extension Attached: Transferable {
    static var transferRepresentation: some TransferRepresentation {
        FileRepresentation(importedContentType: .movie) { try Attached(copying: $0.file) }
        FileRepresentation(importedContentType: .image) { try Attached(copying: $0.file) }
    }
}

struct AttachMenu: View {
    @Environment(\.words) private var words
    let graph: Graph
    let conversationId: String
    let done: () -> Void
    @State private var photos: [PhotosPickerItem] = []
    @State private var browsing = false
    @State private var filming = false
    @State private var denied = false

    var body: some View {
        Card {
            if UIImagePickerController.isSourceTypeAvailable(.camera) {
                PillButton(text: words.app_takePhoto, wide: true) { takePhoto() }
            }
            PhotosPicker(selection: $photos, matching: .any(of: [.images, .videos])) {
                Text(words.app_photos)
                    .letters(Letters.s15, .medium)
                    .frame(maxWidth: .infinity, minHeight: 48)
                    .boxed(radius: 100)
                    .contentShape(Capsule())
            }
            .buttonStyle(.plain)
            PillButton(text: words.app_files, wide: true) { browsing = true }
            if denied { Failure(text: words.app_noCamera) }
            PillButton(text: words.cancel, fill: .quiet, wide: true, action: done)
        }
        .onChange(of: photos) {
            guard !photos.isEmpty else { return }
            let chosen = photos
            Task {
                var files: [Attached] = []
                for one in chosen {
                    if let file = try? await one.loadTransferable(type: Attached.self) { files.append(file) }
                }
                attach(files)
            }
        }
        .fileImporter(isPresented: $browsing, allowedContentTypes: [.item], allowsMultipleSelection: true) { result in
            let urls = (try? result.get()) ?? []
            attach(
                urls.compactMap { url in
                    let opened = url.startAccessingSecurityScopedResource()
                    defer { if opened { url.stopAccessingSecurityScopedResource() } }
                    return try? Attached(copying: url)
                })
        }
        .fullScreenCover(isPresented: $filming) {
            Camera { photo in
                filming = false
                if let photo { attach([photo]) }
            }
            .ignoresSafeArea()
        }
    }

    private func takePhoto() {
        Task {
            if await AVCaptureDevice.requestAccess(for: .video) {
                filming = true
            } else {
                denied = true
            }
        }
    }

    private func attach(_ files: [Attached]) {
        let named = files.map { (name: $0.name, file: $0.file) }
        let conversationId = conversationId
        if !named.isEmpty { graph.tell { $0.attach(conversationId, named) } }
        done()
    }
}

/// The camera of the system, which gives back the picture or nothing.
private struct Camera: UIViewControllerRepresentable {
    let taken: (Attached?) -> Void

    final class Coordinator: NSObject, UIImagePickerControllerDelegate, UINavigationControllerDelegate {
        let taken: (Attached?) -> Void

        init(_ taken: @escaping (Attached?) -> Void) {
            self.taken = taken
        }

        func imagePickerController(
            _: UIImagePickerController, didFinishPickingMediaWithInfo info: [UIImagePickerController.InfoKey: Any]
        ) {
            let data = (info[.originalImage] as? UIImage)?.jpegData(compressionQuality: 0.9)
            taken(data.flatMap { try? Attached(photo: $0) })
        }

        func imagePickerControllerDidCancel(_: UIImagePickerController) {
            taken(nil)
        }
    }

    func makeCoordinator() -> Coordinator {
        Coordinator(taken)
    }

    func makeUIViewController(context: Context) -> UIImagePickerController {
        let picker = UIImagePickerController()
        picker.sourceType = .camera
        picker.delegate = context.coordinator
        return picker
    }

    func updateUIViewController(_: UIImagePickerController, context _: Context) {}
}
