// What the page of files makes of what was read (web/src/files): how a file is told, the tree of the folders and
// what was moved here before the server says so.
import Foundation

/// What a file is, which says how it is drawn and what can be done with it.
public enum FileSort: Sendable {
    case picture, sheet, pdf, text, other
}

private let sheets: Set = ["xlsx", "xlsm", "csv", "tsv"]
private let texts: Set = ["txt", "md", "markdown", "json", "log", "xml", "yaml", "yml", "toml", "ini"]
private let withinAWeek = 7

private func ending(_ name: String) -> String {
    URL(filePath: name).pathExtension.lowercased()
}

public func sortOf(_ file: FileEntry) -> FileSort {
    if file.kind == "image" { return .picture }
    if sheets.contains(ending(file.name)) { return .sheet }
    if file.extension == "pdf" { return .pdf }
    return texts.contains(ending(file.name)) ? .text : .other
}

/// The name without its ending, which the drawing and the line under it already tell.
public func titleOf(_ name: String) -> String {
    guard let ending = name.range(of: "(?<=.)\\.[A-Za-z0-9]{1,8}$", options: .regularExpression) else { return name }
    return String(name[..<ending.lowerBound])
}

private func sortSaid(_ sort: FileSort, _ pages: any PageWords) -> String {
    switch sort {
    case .picture: pages.shelf_picture
    case .sheet: pages.shelf_sheet
    case .pdf: pages.shelf_pdf
    case .text: pages.shelf_text
    case .other: pages.shelf_other
    }
}

/// Who did it: a bot, "você" for who looks, or another person.
public func authorName(_ team: TeamState, _ pages: any PageWords, person: String? = nil, agent: String? = nil)
    -> String
{
    if let agent {
        let name = team.agent(agent).name
        return name.isEmpty ? pages.shelf_someone : name
    }
    guard let person, person != team.me else { return pages.shelf_you }
    return team.workspace?.people.first { $0.id == person }?.name ?? pages.shelf_someone
}

/// "hoje", "ontem", the day of the week within one, or the date.
public func fileDay(
    _ at: Int64, _ words: any Words, _ pages: any PageWords, now: Date = Date(), calendar: Calendar = .current
) -> String {
    let date = Date(timeIntervalSince1970: Double(at) / 1000)
    let locale = Locale(identifier: words.language)
    switch daysBetween(Days.text(date, calendar), Days.text(now, calendar), calendar) {
    case 0: return pages.things_today.lowercased(with: locale)
    case 1: return pages.things_yesterday.lowercased(with: locale)
    case 2..<withinAWeek:
        let formatter = DateFormatter()
        formatter.locale = locale
        formatter.timeZone = calendar.timeZone
        formatter.setLocalizedDateFormatFromTemplate("EEEE")
        return formatter.string(from: date)
    default: return words.shortDay(date, calendar: calendar)
    }
}

/// What is said under the name of a file.
public func fileLine(
    _ file: FileEntry, _ team: TeamState, _ words: any Words, _ pages: any PageWords, now: Date = Date(),
    calendar: Calendar = .current
) -> String {
    let sort = sortOf(file)
    let kind = sortSaid(sort, pages)
    if sort == .picture && file.made, let agent = file.agentId {
        return "\(kind), \(pages.shelf_madeBy(authorName(team, pages, agent: agent)))"
    }
    var authors: String?
    if let person = file.changedBy?.person, let agent = file.changedBy?.agent {
        authors = pages.shelf_both(
            authorName(team, pages, person: person), authorName(team, pages, agent: agent))
    }
    var when = fileDay(file.at, words, pages, now: now, calendar: calendar)
    let changed = Date(timeIntervalSince1970: Double(file.at) / 1000)
    if authors == nil && calendar.isDate(changed, inSameDayAs: now) {
        when += ", \(clock(file.at, locale: Locale(identifier: words.language), calendar: calendar))"
    }
    return [kind, file.pages.map(pages.shelf_pages), authors, when].compactMap(\.self).joined(separator: ", ")
}

/// A folder and how deep it is in the tree.
public struct FolderAt: Sendable, Identifiable {
    public let folder: FileFolder
    public let depth: Int

    public var id: String { folder.id }
}

/// The folders as a tree read from top to bottom.
public func treeOf(_ folders: [FileFolder], under parent: String? = nil, depth: Int = 0) -> [FolderAt] {
    folders.filter { $0.parent == parent }.flatMap {
        [FolderAt(folder: $0, depth: depth)] + treeOf(folders, under: $0.id, depth: depth + 1)
    }
}

extension FileList {
    /// With what the person moved and named, and that still waits to be sent, already in it.
    public func after(_ writes: [Write]) -> FileList {
        writes.reduce(self) { list, write in
            var list = list
            let fields = write.command.fields
            let id = fields["id"]?.string
            switch write.command.type {
            case "moveFile":
                let moved = fields["fileId"]?.string
                for at in list.files.indices where list.files[at].id == moved {
                    list.files[at].folder = fields["folderId"]?.string
                }
            case "removeFileFolder":
                list.folders.removeAll { $0.id == id }
            case "putFileFolder":
                guard let id, let name = fields["name"]?.string else { break }
                if let at = list.folders.firstIndex(where: { $0.id == id }) {
                    list.folders[at].name = name
                } else {
                    list.folders.append(FileFolder(id: id, name: name, parent: fields["parent"]?.string))
                }
            default: break
            }
            return list
        }
    }
}
