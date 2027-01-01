// The files of the person as the phone gives and takes them: chosen here to be kept there, and brought back to
// be shown.
import AnarchyShared
import Foundation

extension Graph {
    /// Keeps what was chosen in the files of the person, into a folder of theirs or out of any. Gives how many
    /// are going; `ended` is told of each, with why it was not kept, or nothing when it was.
    func bring(_ urls: [URL], into folder: String? = nil, ended: @escaping @MainActor (String) -> Void) -> Int {
        guard let session else { return 0 }
        let words = words
        var started = 0
        for url in urls {
            let opened = url.startAccessingSecurityScopedResource()
            let copy = try? Attached(copying: url)
            if opened { url.stopAccessingSecurityScopedResource() }
            guard let copy else { continue }
            started += 1
            Task {
                let status = await session.keepDocument(copy.name, file: copy.file, folder: folder)
                try? FileManager.default.removeItem(at: copy.file)
                // 201 is kept, 200 was kept already.
                let kept = status == 201 || status == 200
                ended(kept ? "" : status.map { words.refusal[String($0)] ?? String($0) } ?? words.pill_offline)
            }
        }
        return started
    }

    /// What the server keeps at `path`, brought to be shown; nothing when it could not be. Only the last one
    /// stays on the phone.
    func fetched(_ path: String, as name: String) async -> URL? {
        guard let session else { return nil }
        let folder = URL.temporaryDirectory.appending(path: "opened", directoryHint: .isDirectory)
        let file = folder.appending(path: URL(filePath: name).lastPathComponent)
        try? FileManager.default.removeItem(at: folder)
        try? FileManager.default.createDirectory(at: folder, withIntermediateDirectories: true)
        return await session.download(path, into: file) ? file : nil
    }
}
