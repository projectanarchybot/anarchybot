// What comes in a file of bots (web/src/sharing/FromFile.svelte, Receive.svelte and Received.svelte): from
// picking it to having it here. A folder of another program first asks what to bring; then everything chosen is
// shown whole before it is accepted.
import AnarchyShared
import SwiftUI
import UniformTypeIdentifiers

/// Past this many there is nothing to walk a folder for.
private let mostWalked = 100

/// The files read on the phone, or the key of the word for why they cannot be.
struct PickedFiles: Sendable, Identifiable {
    let id = UUID()
    var files: [Slim] = []
    var problem: String?
    var folder = false
}

/// A file with its path inside what was chosen.
private struct Chosen {
    let path: String
    let url: URL
    let bytes: Int64
}

private func sized(_ url: URL) -> Int64 {
    Int64((try? url.resourceValues(forKeys: [.fileSizeKey]))?.fileSize ?? 0)
}

/// What a folder holds that may be read.
private func within(_ folder: URL) -> [Chosen] {
    let root = folder.resolvingSymlinksInPath().pathComponents.count
    guard
        let walk = FileManager.default.enumerator(
            at: folder, includingPropertiesForKeys: [.fileSizeKey, .isDirectoryKey])
    else { return [] }
    var found: [Chosen] = []
    for case let url as URL in walk {
        if ["node_modules", ".git"].contains(url.lastPathComponent) {
            walk.skipDescendants()
            continue
        }
        if (try? url.resourceValues(forKeys: [.isDirectoryKey]))?.isDirectory == true { continue }
        let path = url.resolvingSymlinksInPath().pathComponents.dropFirst(root).joined(separator: "/")
        if isBotFile(path) { found.append(Chosen(path: path, url: url, bytes: sized(url))) }
        if found.count > mostWalked { break }
    }
    return found
}

private func picked(_ urls: [URL], folder: Bool) -> PickedFiles {
    // The permission to read what was chosen covers the reading and nothing after it.
    let opened = urls.filter { $0.startAccessingSecurityScopedResource() }
    defer { for url in opened { url.stopAccessingSecurityScopedResource() } }
    let chosen =
        folder
        ? urls.flatMap(within)
        : urls.map { Chosen(path: $0.lastPathComponent, url: $0, bytes: sized($0)) }.filter { isBotFile($0.path) }
    if let problem = problemOfBotFiles(chosen.count, bytes: chosen.reduce(0) { $0 + $1.bytes }) {
        return PickedFiles(problem: problem, folder: folder)
    }
    var read: [Slim] = []
    for file in chosen {
        guard let data = try? Data(contentsOf: file.url) else { return PickedFiles(problem: "notOurs", folder: folder) }
        read.append(slim(BotSource(path: file.path, text: String(decoding: data, as: UTF8.self))))
    }
    return tooBigToRead(read)
        ? PickedFiles(problem: "tooBig", folder: folder) : PickedFiles(files: read, folder: folder)
}

/// The ways in for what comes in a file, and what follows once it is picked.
struct FromFile: View {
    @Environment(\.pages) var pages
    let graph: Graph
    let way: Way
    @State var choosingFiles = false
    @State var choosingFolder = false
    @State var found: PickedFiles?

    var body: some View {
        Flow {
            PillButton(text: pages.sharing_haveFile) { choosingFiles = true }
                .accessibilityIdentifier("haveFile")
                .fileImporter(
                    isPresented: $choosingFiles, allowedContentTypes: [.item], allowsMultipleSelection: true
                ) { read($0, folder: false) }
            PillButton(text: pages.sharing_fromElsewhere) { choosingFolder = true }
                .fileImporter(
                    isPresented: $choosingFolder, allowedContentTypes: [.folder], allowsMultipleSelection: false
                ) { read($0, folder: true) }
        }
        .sheet(item: $found) { ReceiveSheet(graph: graph, way: way, picked: $0) }
    }

    private func read(_ result: Result<[URL], any Error>, folder: Bool) {
        guard let urls = try? result.get(), !urls.isEmpty else { return }
        Task { found = await Task.detached { picked(urls, folder: folder) }.value }
    }
}

/// Shows what comes in the files and keeps what the person accepts.
struct ReceiveSheet: View {
    @Environment(\.words) var words
    @Environment(\.pages) var pages
    @Environment(\.dismiss) var dismiss
    let graph: Graph
    let way: Way
    let picked: PickedFiles
    @State var read: BotsRead?
    @State var problem: String?
    @State var failed = ""
    /// A folder is chosen from before it is read through.
    @State var choosing = false
    /// One for each bot and then each skill of nobody.
    @State var taken: [Bool] = []
    @State var memories = false
    @State var accepting = false

    private var chosen: [Int] { taken.indices.filter { taken[$0] } }

    var body: some View {
        let count = chosen.count + (memories ? 1 : 0)
        SheetBox(title: choosing ? pages.sharing_bringTitle : pages.sharing_receiveTitle) {
            if let why = problem ?? picked.problem {
                Failure(text: said(why))
            } else if let read {
                if choosing {
                    choices(read)
                } else {
                    received(read)
                    if memories && !read.memories.isEmpty {
                        Note("\(pages.sharing_memories(notesIn(read.memories))). \(pages.sharing_reviewEach).")
                    }
                }
            } else if failed.isEmpty {
                Note(pages.settingsPage_loading)
            }
            Failure(text: failed)
        } foot: {
            VStack(spacing: 8) {
                if read != nil && problem == nil {
                    if choosing {
                        Submit(text: pages.sharing_bring(count)) { choosing = false }.disabled(count == 0)
                    } else {
                        Submit(text: pages.sharing_accept, action: accept)
                            .disabled(accepting)
                            .accessibilityIdentifier("acceptBots")
                    }
                }
                PillButton(text: words.cancel, fill: .quiet, wide: true) { dismiss() }
            }
        }
        .task { await ask() }
    }

    private func said(_ problem: String) -> String {
        switch problem {
        case "newer": pages.sharing_problems_newer
        case "broken": pages.sharing_problems_broken
        case "tooBig": pages.sharing_problems_tooBig
        case "tooMany": pages.sharing_problems_tooMany
        case "invalid": pages.sharing_problems_invalid
        default: pages.sharing_problems_notOurs
        }
    }

    private func ask() async {
        guard picked.problem == nil, !picked.files.isEmpty, let session = graph.session else { return }
        let (told, reason): (BotsRead?, String?) = await session.told(
            .readBots(picked.files.map(\.source)), "botsRead")
        guard let told else {
            failed = words.refused(reason)
            return
        }
        if let why = told.problem {
            problem = why
            return
        }
        taken = Array(repeating: true, count: told.bots.count + told.skills.count)
        // With nothing to turn on, the memories are all there is to bring.
        memories = !picked.folder || taken.isEmpty
        choosing = picked.folder
        read = told
    }

    @ViewBuilder
    private func choices(_ read: BotsRead) -> some View {
        ForEach(read.bots.indices, id: \.self) { at in
            let bot = read.bots[at]
            let note =
                bot.routines.isEmpty ? pages.sharing_nameAndWay : pages.sharing_nameWayRoutines(bot.routines.count)
            CheckLine(name: bot.name, on: taken[at], detail: note) { taken[at] = $0 }
        }
        ForEach(read.skills.indices, id: \.self) { at in
            let here = read.bots.count + at
            CheckLine(name: read.skills[at].name, on: taken[here], detail: pages.sharing_oneSkill) { taken[here] = $0 }
        }
        if !read.memories.isEmpty {
            CheckLine(
                name: pages.sharing_memories(notesIn(read.memories)), on: memories, detail: pages.sharing_reviewEach
            ) { memories = $0 }
        }
        Note(pages.sharing_allOff)
    }

    /// Everything chosen, whole.
    @ViewBuilder
    private func received(_ read: BotsRead) -> some View {
        let bots = read.bots.indices.filter { chosen.contains($0) }.map { read.bots[$0] }
        let loose = read.skills.indices.filter { chosen.contains(read.bots.count + $0) }.map { read.skills[$0] }
        if read.hidden { Failure(text: pages.sharing_hidden) }
        if read.long { Failure(text: pages.sharing_long) }
        ForEach(bots.indices, id: \.self) { at in
            let bot = bots[at]
            HStack(spacing: 14) {
                BotFace(shape: bot.shape, tone: tone(bot.color), size: 56, state: .resting)
                VStack(alignment: .leading, spacing: 2) {
                    Title(bot.name, size: Letters.s18)
                    Note(bot.role)
                }
            }
            knows(bot.skills, way: bot.way)
            tasks(bot)
        }
        knows(loose, way: "")
        if !read.ignored.isEmpty { Note(pages.sharing_ignored(read.ignored.joined(separator: ", "))) }
        if !bots.isEmpty {
            LockNote(
                text: bots.count == 1 ? pages.sharing_noPermission(bots[0].name) : pages.sharing_noPermissions)
        }
    }

    @ViewBuilder
    private func knows(_ skills: [ShownSkill], way: String) -> some View {
        if !skills.isEmpty || !way.isEmpty {
            ReceivedPart(
                art: Icons.bookOpen, tone: "blue",
                title: skills.isEmpty ? pages.sharing_way : pages.sharing_learned(skills.count),
                detail: pages.sharing_readWhole, action: pages.sharing_read
            ) {
                if !way.isEmpty {
                    Named(pages.sharing_way)
                    Text(way).letters(Letters.s13)
                }
                ForEach(skills.indices, id: \.self) { at in
                    let skill = skills[at]
                    Named(skill.name)
                    Note(skill.about)
                    Text(skill.text).letters(Letters.s13)
                    if !skill.files.isEmpty { Note(skill.files.joined(separator: ", ")) }
                }
            }
        }
    }

    @ViewBuilder
    private func tasks(_ bot: ShownBot) -> some View {
        let all = bot.routines + bot.automations
        if !all.isEmpty {
            ReceivedPart(
                art: Icons.alarmClock, tone: "orange",
                title: bot.automations.isEmpty
                    ? pages.sharing_routines(all.count) : pages.sharing_routinesAndMore(all.count),
                detail: pages.sharing_arriveOff, action: pages.sharing_see
            ) {
                ForEach(all.indices, id: \.self) { at in
                    let task = all[at]
                    Named(task.name)
                    Note(set(task))
                    ForEach(task.tasks, id: \.self) { Text($0).letters(Letters.s13) }
                }
            }
        }
    }

    /// When it runs, or what sets it off.
    private func set(_ task: ShownTask) -> String {
        if let when = task.when { return describeWhen(words, pages, when) }
        let (lead, word) = eventSaid(pages, task.event ?? "")
        return "\(lead) \(word)".trimmingCharacters(in: .whitespaces)
    }

    private func accept() {
        guard let read, let session = graph.session else { return }
        accepting = true
        failed = ""
        let agentId = newId()
        let picks = chosen
        let text = memories && !read.memories.isEmpty ? read.memories : nil
        Task {
            if let reason = await keep(read, picks, as: agentId, with: text, by: session) {
                failed = reason
                accepting = false
                return
            }
            dismiss()
            if picks.contains(where: { $0 < read.bots.count }) {
                way.go(.form("agentes", agentId))
            } else if text != nil {
                way.go(.page("sobre"))
            }
        }
    }

    /// Sends the attachments, then the bots, then what was kept about the person. Why it stopped, or nothing.
    private func keep(
        _ read: BotsRead, _ picks: [Int], as agentId: String, with text: String?, by session: Session
    ) async -> String? {
        if !picks.isEmpty {
            var sources: [BotSource] = []
            for file in picked.files {
                var ids: [String] = []
                for attached in file.carried {
                    let copy = URL.temporaryDirectory.appending(path: newId())
                    defer { try? FileManager.default.removeItem(at: copy) }
                    guard (try? attached.bytes().write(to: copy)) != nil,
                        let id = await session.keepSkillFile(attached.name, file: copy)
                    else { return words.pill_offline }
                    ids.append(id)
                }
                sources.append(file.kept(ids))
            }
            if let reason = await session.refusal(.acceptBots(sources, chosen: picks, agentId: agentId)) {
                return words.refused(reason)
            }
        }
        guard let text else { return nil }
        let (_, reason) = await session.bring(text)
        return reason.map { words.refused($0) }
    }
}

/// One part of what arrives, and all of it on touch.
private struct ReceivedPart<Content: View>: View {
    let art: Art
    let tone: String
    let title: String
    let detail: String
    let action: String
    @ViewBuilder let content: Content
    @State var open = false

    var body: some View {
        HStack(spacing: 12) {
            Tile(art: art, tone: tone)
            VStack(alignment: .leading, spacing: 2) {
                Text(title).letters(Letters.s15, .semibold)
                Note(detail)
            }
            .frame(maxWidth: .infinity, alignment: .leading)
            PillButton(text: action, height: 44) { open.toggle() }
        }
        .padding(.horizontal, 14)
        .padding(.vertical, 8)
        .frame(minHeight: 60)
        .background(Tint.field, in: RoundedRectangle(cornerRadius: 18))
        if open {
            VStack(alignment: .leading, spacing: 12) { content }.padding(.horizontal, 14)
        }
    }
}
