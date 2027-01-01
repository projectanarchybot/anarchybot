// Everything of the server in one place, each thing with the button that solves it (web/src/care and the
// Android ServerCare.kt): the card, what putting it right found, the backups to go back to, what happened and
// the removal.
import AnarchyShared
import SwiftUI

/// How often it is asked how far the looking goes.
private let fixingEvery = Duration.milliseconds(700)
/// And how the program fares, only while it is busy with itself.
private let busyEvery = Duration.seconds(1)

private enum CareSheet: String, Identifiable {
    case repair, happened, remove
    var id: String { rawValue }
}

struct ServerCareCard: View {
    @Environment(\.words) var words
    @Environment(\.pages) var pages
    @Environment(\.dynamicTypeSize) private var letters
    let graph: Graph
    let way: Way
    let settings: ServerSettings
    /// Does it and asks for the settings again.
    let change: @MainActor ([Command]) -> Void
    @State private var checkup: Checkup?
    @State private var space: Space?
    @State private var program: ServerProgram?
    @State private var failed = ""
    @State private var opened: CareSheet?

    private var online: Bool { graph.team.link == .online }
    private var paused: Bool { graph.team.workspace?.botsPaused == true }

    var body: some View {
        Card {
            head
            Failure(text: failed)
            programRow
            backupRow
            spaceRow
            SwitchLine(
                label: pages.care_server_bots,
                on: Binding(get: { !paused }, set: { on in Task { await tend(.setBotsPaused(!on)) } }),
                help: paused ? pages.care_server_pausedHelp : pages.care_server_pauseHelp)
            Divider()
            doors
            PillButton(text: pages.care_removing_open, fill: .quiet, wide: true) { opened = .remove }
                .accessibilityIdentifier("removeServer")
        }
        .task(id: online) {
            if online {
                await look()
                await tend(.general())
            }
        }
        .task(id: program?.busy) {
            while program?.busy != nil && (try? await Task.sleep(for: busyEvery)) != nil {
                await tend(.general())
            }
        }
        .sheet(item: $opened) { sheet in
            Group {
                switch sheet {
                case .repair:
                    RepairSheet(graph: graph, way: way, settings: settings) {
                        Task { await look() }
                        change([])
                    }
                case .happened: HappenedSheet(graph: graph)
                case .remove: RemoveSheet(graph: graph, settings: settings)
                }
            }
            // The card goes quiet without a network; what rose from it must still close.
            .environment(\.isEnabled, true)
        }
    }

    private var head: some View {
        Flow(spacing: 12) {
            Icon(art: Icons.server, ink: Tint.green, size: 24, lit: true)
            Title(graph.team.workspace?.serverName ?? pages.settingsPage_groups["tudo"] ?? "", size: Letters.s16)
            if let checkup {
                if checkup.problems.isEmpty {
                    Tag(pages.care_server_fine, dot: Tint.green)
                } else {
                    Tag(pages.care_server_attention, ink: Tint.orangeInk, fill: Tint.orangeSoft)
                }
            }
        }
    }

    private var programRow: some View {
        DetailRow(
            title: pages.care_server_program, detail: said(of: program, pages), wrong: program?.problem != nil
        ) {
            // The image of a container is changed where it is run.
            if let program, !program.contained {
                let update = program.latest != nil
                PillButton(text: update ? pages.general_update : pages.general_look, height: 44) {
                    Task { await tend(update ? .updateProgram() : .lookProgram()) }
                }
                .disabled(program.busy != nil)
                .accessibilityIdentifier("program")
            }
        }
    }

    private var backupRow: some View {
        let backup = settings.backup
        let copied =
            backup.map { backup in
                backup.failed ? pages.backup_failed : backup.at.map { words.writtenAt($0) } ?? pages.backup_none
            } ?? pages.settingsPage_loading
        return DetailRow(title: pages.care_server_copy, detail: copied, wrong: backup?.failed == true) {
            PillButton(text: pages.care_server_copyNow, height: 44) { change([.backUp()]) }
                .accessibilityIdentifier("copyNow")
        }
    }

    private var spaceRow: some View {
        let free =
            space.map { room in
                let left = words.fileSize(max(0, room.total - room.used))
                return room.cleanable > 0
                    ? pages.care_server_freeAndCleanable(left, words.fileSize(room.cleanable))
                    : pages.care_server_free(left)
            } ?? pages.settingsPage_loading
        return DetailRow(title: pages.care_server_space, detail: free) {
            if (space?.cleanable ?? 0) > 0 {
                PillButton(text: pages.care_server_clean, height: 44) { Task { await measure(.cleanSpace()) } }
            }
        }
    }

    private var doors: some View {
        let layout =
            letters.isAccessibilitySize
            ? AnyLayout(VStackLayout(spacing: 8)) : AnyLayout(HStackLayout(spacing: 8))
        return layout {
            PillButton(text: pages.care_fixing_title, wide: true) { opened = .repair }
                .accessibilityIdentifier("repair")
            PillButton(text: pages.care_happened_title, fill: .quiet, wide: true) { opened = .happened }
                .accessibilityIdentifier("happened")
        }
    }

    private func look() async {
        let (found, reason): (Checkup?, String) = await graph.answered(.checkup(), "care")
        checkup = found ?? checkup
        failed = reason
        await measure(.space())
    }

    private func measure(_ command: Command) async {
        let (found, reason): (Space?, String) = await graph.answered(command, "care")
        space = found ?? space
        if !reason.isEmpty { failed = reason }
    }

    private func tend(_ command: Command) async {
        let (found, reason): (General?, String) = await graph.answered(command, "general")
        program = found?.program ?? program
        failed = reason
    }
}

private struct RepairSheet: View {
    @Environment(\.words) var words
    @Environment(\.pages) var pages
    @Environment(\.dismiss) var dismiss
    let graph: Graph
    let way: Way
    let settings: ServerSettings
    /// The card says how the server is after it.
    let changed: () -> Void
    @State private var fixing: Fixing?
    @State private var failed = ""
    @State private var entering: ProviderAccount?
    @State private var restoring = false

    var body: some View {
        SheetBox(title: pages.care_fixing_title) {
            Failure(text: failed)
            ForEach(Array((fixing?.found ?? []).enumerated()), id: \.offset) { found in
                row(found.element)
            }
            if fixing?.running == true, let now = fixing?.now {
                Text(pages.care_fixing_looking(pages.care_fixing_parts[now] ?? ""))
                    .letters().foregroundStyle(Tint.muted)
            }
            if fixing == nil && failed.isEmpty {
                Text(pages.settingsPage_loading).letters().foregroundStyle(Tint.muted)
            }
            if fixing?.running != true {
                PillButton(text: pages.care_fixing_again, wide: true) { Task { await start() } }
            }
            PillButton(text: words.close, fill: .quiet, wide: true) { dismiss() }
        }
        .task { await start() }
        .task(id: fixing?.running) {
            while fixing?.running == true && (try? await Task.sleep(for: fixingEvery)) != nil {
                await ask(.fixing())
            }
            if fixing?.running == false { changed() }
        }
        .sheet(item: $entering) {
            Task { await start() }
        } content: { account in
            EnterSheet(graph: graph, account: account)
        }
        .sheet(isPresented: $restoring) {
            BackupSheet(graph: graph, copies: settings.backup?.copies ?? [])
        }
    }

    @ViewBuilder
    private func row(_ found: FixFound) -> some View {
        let needs = found.state == "needs"
        let signedOut = needs && found.why == "signedOut" ? pages.care_fixing_account[found.part] : nil
        let detail =
            needs
            ? pages.care_fixing_why[found.why ?? ""] ?? ""
            : found.state == "fine"
                ? pages.care_fixing_fine
                : toolNames[found.part] != nil ? pages.care_fixing_installedAgain : pages.care_fixing_fixed
        DetailRow(title: signedOut ?? pages.care_fixing_parts[found.part] ?? "", detail: detail) {
            if needs {
                Icon(art: Icons.triangleAlert, ink: Tint.orange, size: 24)
            } else {
                Icon(art: Icons.check, ink: .white, size: 14)
                    .frame(width: 24, height: 24)
                    .background(Tint.green, in: Circle())
            }
        } end: {
            if let remedy = remedy(of: found, settings.accounts) { button(remedy) }
        }
    }

    @ViewBuilder
    private func button(_ remedy: Remedy) -> some View {
        switch remedy {
        case .enter(let account):
            PillButton(text: pages.care_fixing_enter, height: 44) { entering = account }
        case .accounts:
            // The card that installs it is in another section.
            PillButton(text: pages.care_fixing_enter, height: 44) {
                dismiss()
                way.go(.section(.provedores))
            }
        case .restore:
            PillButton(text: pages.copies_door, height: 44) { restoring = true }
        case .clean:
            PillButton(text: pages.care_server_clean, height: 44) { solve(.cleanSpace()) }
        case .copy:
            PillButton(text: pages.care_server_copyNow, height: 44) { solve(.backUp()) }
        }
    }

    private func start() async {
        await ask(.fix())
    }

    private func ask(_ command: Command) async {
        let (found, reason): (Fixing?, String) = await graph.answered(command, "care")
        fixing = found ?? fixing
        failed = reason
    }

    /// Does something that may put it right, and looks again.
    private func solve(_ command: Command) {
        Task {
            failed = await graph.refused(command)
            if failed.isEmpty { await start() }
        }
    }
}

/// The backups to go back to: one is chosen, what leaves with it is read, and only then it is done.
private struct BackupSheet: View {
    @Environment(\.words) var words
    @Environment(\.pages) var pages
    @Environment(\.dismiss) var dismiss
    let graph: Graph
    let copies: [KeptBackup]
    @State private var moments: Moments?
    @State private var ahead: Ahead?
    @State private var failed = ""
    @State private var sent = false
    @State private var going = false

    var body: some View {
        SheetBox(title: ahead.map { pages.copies_sure(words.writtenAt($0.at)) } ?? pages.copies_door) {
            Failure(text: failed)
            if going {
                Text(pages.care_moments_going).letters()
            } else if let ahead {
                leaving(ahead)
            } else {
                listed
            }
            PillButton(text: words.close, fill: .quiet, wide: true) { dismiss() }
        }
        .task {
            let (found, reason): (Moments?, String) = await graph.answered(.moments(), "care")
            moments = found
            failed = reason
        }
    }

    @ViewBuilder
    private func leaving(_ ahead: Ahead) -> some View {
        if let first = ahead.first {
            let today = Calendar.current.isDateInToday(Date(timeIntervalSince1970: Double(first) / 1000))
            Text(pages.copies_leaves(ahead.messages, ahead.files, today)).letters()
        } else {
            Text(pages.copies_nothing).letters()
        }
        DetailRow(title: pages.copies_stops, detail: pages.copies_using(ahead.people ?? 1)) {
            Icon(art: Icons.triangleAlert, ink: Tint.orange, size: 24)
        } end: {
            EmptyView()
        }
        Submit(text: pages.care_moments_go) { goBack(ahead.at) }
            .disabled(sent)
            .accessibilityIdentifier("goBack")
    }

    @ViewBuilder
    private var listed: some View {
        if moments == nil && failed.isEmpty {
            Text(pages.settingsPage_loading).letters().foregroundStyle(Tint.muted)
        }
        if moments?.went?.failed == true { Failure(text: pages.care_moments_failed) }
        let point = moments?.points.first
        if let point {
            kept(words.writtenAt(point.at), pages.care_moments_before(point.name), at: point.at)
        }
        ForEach(copies, id: \.at) { copy in
            kept(
                copy.before ? pages.copies_before : pages.copies_copy(words.writtenAt(copy.at)),
                pages.copies_checked(words.fileSize(copy.bytes)), at: copy.at)
        }
        if moments != nil && point == nil && copies.isEmpty {
            Text(pages.care_moments_none).letters().foregroundStyle(Tint.muted)
        }
    }

    private func kept(_ title: String, _ detail: String, at: Int64) -> some View {
        DetailRow(title: title, detail: detail) {
            PillButton(text: pages.care_moments_go, height: 44) { look(at) }
                .accessibilityLabel("\(pages.care_moments_go): \(title)")
        }
    }

    private func look(_ at: Int64) {
        Task {
            let (found, reason): (Ahead?, String) = await graph.answered(.ahead(at), "care")
            ahead = found
            failed = reason
        }
    }

    private func goBack(_ at: Int64) {
        sent = true
        Task {
            failed = await graph.refused(.goBack(at))
            if failed.isEmpty { going = true } else { sent = false }
        }
    }
}

private struct HappenedSheet: View {
    @Environment(\.words) var words
    @Environment(\.pages) var pages
    @Environment(\.dismiss) var dismiss
    let graph: Graph
    @State private var happened: Happened?
    @State private var failed = ""

    var body: some View {
        SheetBox(title: pages.care_happened_title) {
            Failure(text: failed)
            if let marks = happened?.marks {
                if marks.isEmpty { Text(pages.care_happened_none).letters().foregroundStyle(Tint.muted) }
                ForEach(Array(marks.enumerated()), id: \.offset) { mark in
                    if let one = told(mark.element, words, pages) {
                        DetailRow(title: one.title, detail: one.detail) {
                            Icon(art: one.art, ink: tone(one.tone), size: 28, lit: true)
                        } end: {
                            EmptyView()
                        }
                    }
                }
            } else if failed.isEmpty {
                Text(pages.settingsPage_loading).letters().foregroundStyle(Tint.muted)
            }
            if !failed.isEmpty {
                PillButton(text: pages.care_fixing_again, wide: true) { Task { await read() } }
            }
            PillButton(text: words.close, fill: .quiet, wide: true) { dismiss() }
        }
        .task { await read() }
    }

    private func read() async {
        let (found, reason): (Happened?, String) = await graph.answered(.happened(), "care")
        happened = found ?? happened
        failed = reason
    }
}

private struct RemoveSheet: View {
    @Environment(\.words) var words
    @Environment(\.pages) var pages
    @Environment(\.dismiss) var dismiss
    let graph: Graph
    let settings: ServerSettings
    @State private var sends = false
    @State private var copy = true
    @State private var typed = ""
    /// Never kept.
    @State private var password = ""
    @State private var failed = ""
    @State private var sent = false
    @State private var entering = false

    private var name: String { graph.team.workspace?.serverName ?? "anarchy" }
    private var needsCode: Bool { settings.terminal?.needsCode == true }
    private var byAccount: Bool { graph.session?.server.computer != nil && Keeper.Safe().signed() != nil }
    private var ready: Bool {
        !sent && !typed.trimmingCharacters(in: .whitespaces).isEmpty
            && (!needsCode || byAccount && !password.isEmpty)
    }

    var body: some View {
        SheetBox(title: pages.care_removing_title(name)) {
            Failure(text: failed)
            Text(pages.care_removing_text).letters()
            SwitchLine(
                label: pages.care_removing_copy, on: $copy,
                help: sends ? pages.care_removing_send : pages.care_removing_download)
            Text(pages.care_removing_type(name)).letters(Letters.s15, .medium)
            PillField(hint: "", asks: pages.care_removing_type(name), text: $typed)
                .accessibilityIdentifier("removeName")
            if needsCode { proof }
            PillButton(text: pages.care_removing_go, fill: .strong, height: 52, wide: true, action: remove)
                .disabled(!ready)
                .accessibilityIdentifier("removeGo")
            PillButton(text: words.cancel, fill: .quiet, wide: true) { dismiss() }
        }
        // Without an answer, the backup is offered as a download.
        .task {
            let (found, _): (CopiesSent?, String) = await graph.answered(.copies(), "care")
            sends = found?.sends == true
        }
        // Over the sheet, which keeps what was filled in; once in, it closes by itself.
        .fullScreenCover(isPresented: Binding(get: { entering && !byAccount }, set: { entering = $0 })) {
            Entrance(graph: graph, expired: false)
        }
    }

    @ViewBuilder
    private var proof: some View {
        if byAccount {
            Text(pages.places_proveText).letters().foregroundStyle(Tint.muted)
            Text(words.app_account_password).letters(Letters.s15, .medium)
            PillField(hint: "", asks: words.app_account_password, text: $password, secret: true)
                .textContentType(.password)
                .accessibilityIdentifier("removePassword")
        } else {
            Text(words.app_account_again).letters().foregroundStyle(Tint.muted)
            Submit(text: words.app_account_signIn) { entering = true }
                .accessibilityIdentifier("removeSignIn")
        }
    }

    private func remove() {
        guard names(typed, name) else {
            failed = pages.care_removing_wrongName
            return
        }
        failed = ""
        sent = true
        Task {
            if needsCode {
                await confirmThenSend()
            } else {
                await send(nil)
            }
        }
    }

    /// The server says where it is to be confirmed, and the password confirms it there.
    private func confirmThenSend() async {
        let (page, reason): (String?, String) = await graph.answered(.confirmPerson("removeServer"), "link")
        guard let page, let asked = askedOf(page), let token = Keeper.Safe().signed()?.token,
            let computer = graph.session?.server.computer
        else { return refused(reason) }
        switch await graph.account.confirm(token, computer: computer, password: password, of: asked) {
        case .success(let confirmation): await send(confirmation)
        // An account that is over is let go of, so that the sheet offers the way back in.
        case .failure(let refusing) where refusing.why == .signedOut:
            graph.signingIn.expired()
            refused("")
        case .failure(let refusing): refused(said(.failed(refusing.why, wait: refusing.wait), words, pages))
        }
    }

    /// Answered once the backup is out, over which the sheet of the removal shows meanwhile.
    private func send(_ confirmation: String?) async {
        let written = typed.trimmingCharacters(in: .whitespacesAndNewlines)
        let reason = await graph.refused(.removeServer(written, copy: copy, code: confirmation))
        if reason.isEmpty { dismiss() } else { refused(reason) }
    }

    private func refused(_ reason: String) {
        sent = false
        failed = reason
    }
}

extension Graph {
    /// What the server answers, or why it did not, in words.
    func answered<Answer: Decodable & Sendable>(_ command: Command, _ field: String) async -> (Answer?, String) {
        guard let session else { return (nil, "") }
        let (found, reason): (Answer?, String?) = await session.told(command, field)
        return (found, words.refused(reason))
    }

    /// Why the server did not do it, in words; nothing when it did.
    func refused(_ command: Command) async -> String {
        guard let session else { return "" }
        return words.refused(await session.refusal(command))
    }
}
