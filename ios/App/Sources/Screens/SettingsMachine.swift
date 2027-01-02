// The server in the settings (web/src/settings/sections/Servidor.svelte): its name and how it is, the program,
// and a line for each of the other things, which open over the screen.
import AnarchyShared
import SwiftUI

/// How it is asked how the program fares, only while it is busy with itself.
private let busyEvery = Duration.seconds(1)
/// The longest name of a server.
private let nameMost = 40

private enum ServerSheet: String, Identifiable {
    case backup, space, zone, repair, rest
    var id: String { rawValue }
}

struct ServerPart: View {
    @Environment(\.words) private var words
    @Environment(\.pages) private var pages
    let graph: Graph
    let way: Way
    let settings: ServerSettings
    /// Does it and asks for the settings again.
    let change: @MainActor ([Command]) -> Void
    @State var checkup: Checkup?
    @State var space: Space?
    @State var general: General?
    @State var failed = ""
    @State private var opened: ServerSheet?

    var body: some View {
        VStack(alignment: .leading, spacing: 14) {
            ServerHead(graph: graph, attention: checkup?.problems.isEmpty == false)
            Failure(text: failed)
            if let general, let program = general.program {
                ProgramCard(graph: graph, program: program, atWork: general.atWork) { command in
                    Task { await tend(command) }
                }
            }
            rows
        }
        .task(id: graph.team.link == .online) {
            if graph.team.link == .online {
                await look()
                await tend(.general())
            }
        }
        .task(id: general?.program?.busy) {
            while general?.program?.busy != nil, (try? await Task.sleep(for: busyEvery)) != nil {
                await tend(.general())
            }
        }
        .sheet(item: $opened) { sheet in
            Group {
                switch sheet {
                case .backup: BackupRow(graph: graph, backup: settings.backup, copied: copied) { change([]) }
                case .space: spaceSheet
                case .zone: ZoneSheet(time: general?.time) { command in Task { await tend(command) } }
                case .repair:
                    RepairSheet(graph: graph, way: way, settings: settings) {
                        Task { await look() }
                        change([])
                    }
                case .rest: RestSheet(graph: graph, settings: settings)
                }
            }
            // The screen goes quiet without a network; what rose from it must still close.
            .environment(\.isEnabled, true)
        }
    }

    private var rows: some View {
        Card(spacing: 0) {
            row(.backup, pages.settingsPage_groups["backup"] ?? "", copied, "serverBackup")
            Divider()
            row(.space, pages.settingsPage_server_storage, used, "serverSpace")
            Divider()
            row(.zone, pages.settingsPage_server_zone, zone, "serverZone")
            Divider()
            row(.repair, pages.settingsPage_server_diagnosis, checked, "repair")
            Divider()
            row(.rest, pages.settingsPage_server_rest, "", "serverRest")
        }
    }

    private func row(_ sheet: ServerSheet, _ title: String, _ note: String, _ id: String) -> some View {
        SettingsRow(title: title, note: note) { opened = sheet }
            .accessibilityIdentifier(id)
    }

    private var copied: String {
        guard let backup = settings.backup else { return pages.settingsPage_loading }
        if backup.failed { return pages.backup_failed }
        return backup.at.map { words.writtenAt($0) } ?? pages.backup_none
    }

    private var used: String {
        guard let space else { return pages.settingsPage_loading }
        return "\(words.fileSize(space.used)) \(pages.outOf(words.fileSize(space.total)))"
    }

    private var zone: String {
        guard let time = general?.time else { return pages.settingsPage_loading }
        if let fixed = time.fixed { return fixed.replacingOccurrences(of: "_", with: " ") }
        return "\(pages.settingsPage_server_automatic), \(zoneSaid(time.zone, words.locale))"
    }

    private var checked: String {
        guard let problems = checkup?.problems else { return pages.settingsPage_loading }
        return problems.isEmpty ? pages.settingsPage_server_checkedToday : pages.care_server_attention
    }

    private var spaceSheet: some View {
        SheetBox(title: pages.settingsPage_server_storage) {
            Failure(text: failed)
            Text(used).letters()
            if let space, space.cleanable > 0 {
                let free = words.fileSize(max(0, space.total - space.used))
                Note(pages.care_server_freeAndCleanable(free, words.fileSize(space.cleanable)))
                PillButton(text: pages.care_server_clean, wide: true) { Task { await measure(.cleanSpace()) } }
                    .accessibilityIdentifier("cleanSpace")
            }
            PillButton(text: words.close, fill: .quiet, wide: true) { opened = nil }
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
        general = found ?? general
        failed = reason
    }
}

/// A zone as people call its clock.
private func zoneSaid(_ zone: String?, _ locale: Locale) -> String {
    let name = zone.flatMap { TimeZone(identifier: $0) }?.localizedName(for: .generic, locale: locale)
    return name.map(clockName) ?? zone ?? ""
}

/// The server by its name, how it is and, for who takes care of it, the way to name it anew.
struct ServerHead: View {
    @Environment(\.words) private var words
    @Environment(\.pages) private var pages
    let graph: Graph
    var attention = false
    @State var renaming = false
    @State var failed = ""

    var body: some View {
        HStack(spacing: 12) {
            HStack(spacing: 12) {
                Icon(art: Icons.server, ink: Tint.orange, size: 40, lit: true)
                VStack(alignment: .leading, spacing: 2) {
                    Text(graph.team.workspace?.serverName ?? pages.preparing_server_unnamed)
                        .letters(Letters.s16, .semibold)
                    if graph.team.link == .online {
                        Note(attention ? pages.care_server_attention : pages.settingsPage_server_activeShort)
                    }
                }
                .frame(maxWidth: .infinity, alignment: .leading)
            }
            .accessibilityElement(children: .combine)
            if graph.team.who.manages {
                PillButton(text: pages.settingsPage_server_rename, height: 44) { renaming = true }
                    .accessibilityIdentifier("renameServer")
            }
        }
        .sheet(isPresented: $renaming) {
            RenameSheet(graph: graph) { name in
                Task { failed = await graph.refused(.setServerName(name)) }
            }
            .environment(\.isEnabled, true)
        }
        Failure(text: failed)
    }
}

/// With nothing written the server goes back to the name of its computer.
private struct RenameSheet: View {
    @Environment(\.words) private var words
    @Environment(\.pages) private var pages
    @Environment(\.dismiss) private var dismiss
    let graph: Graph
    let save: (String) -> Void
    @State var typed = ""

    var body: some View {
        SheetBox(title: pages.preparing_server_change) {
            FieldLabel(pages.preparing_server_name)
            PillField(
                hint: graph.team.workspace?.serverName ?? pages.preparing_server_unnamed,
                asks: pages.preparing_server_name, text: $typed
            )
            .accessibilityIdentifier("serverName")
            Note(pages.preparing_server_help)
            Submit(text: words.form_save) {
                save(String(typed.trimmingCharacters(in: .whitespacesAndNewlines).prefix(nameMost)))
                dismiss()
            }
            .accessibilityIdentifier("saveServerName")
            PillButton(text: words.cancel, fill: .quiet, wide: true) { dismiss() }
        }
        .onAppear {
            if graph.team.workspace?.serverNamed == true { typed = graph.team.workspace?.serverName ?? "" }
        }
    }
}

private struct ProgramCard: View {
    @Environment(\.pages) private var pages
    let graph: Graph
    let program: ServerProgram
    let atWork: [AtWork]
    let tend: (Command) -> Void
    @State var asking = false

    var body: some View {
        Card {
            Title(pages.settingsPage_groups["programa"] ?? "", size: Letters.s16)
            // The image of a container, and a package of the system, are changed where they are installed.
            if !program.contained && !program.packaged {
                SwitchLine(
                    label: pages.general_selfUpdate,
                    on: Binding(get: { program.selfUpdate }, set: { tend(.setSelfUpdate($0)) }),
                    help: pages.general_selfUpdateHelp)
                Divider()
            }
            version
            Divider()
            restart
        }
        .sheet(isPresented: $asking) {
            RestartAsk(graph: graph, atWork: atWork, tend: tend).environment(\.isEnabled, true)
        }
    }

    private var version: some View {
        let newer = program.newer
        let waits = newer != nil && program.busy == nil && program.problem == nil
        return DetailRow(
            title: newer.map { pages.general_available($0) } ?? pages.care_server_program,
            detail: waits ? pages.general_current(program.version) : said(of: program, pages),
            wrong: program.problem != nil
        ) {
            if !program.contained {
                let update = program.latest != nil
                PillButton(
                    text: update ? pages.general_update : pages.general_look, fill: update ? .strong : .outline,
                    height: 44
                ) { tend(update ? .updateProgram() : .lookProgram()) }
                .disabled(program.busy != nil)
                .accessibilityIdentifier("program")
            }
        }
    }

    private var restart: some View {
        let restarting = program.busy == "restarting"
        return DetailRow(
            title: pages.general_restart,
            detail: restarting ? pages.general_restarting : pages.general_restartHelp
        ) {
            PillButton(text: restarting ? pages.general_now : pages.general_restart, height: 44) {
                // With nobody at work there is nothing to wait for.
                if restarting {
                    tend(.restart(atOnce: true))
                } else if atWork.isEmpty {
                    tend(.restart(atOnce: false))
                } else {
                    asking = true
                }
            }
            .accessibilityIdentifier("restart")
        }
    }
}

private struct RestartAsk: View {
    @Environment(\.pages) private var pages
    @Environment(\.dismiss) private var dismiss
    let graph: Graph
    let atWork: [AtWork]
    let tend: (Command) -> Void

    var body: some View {
        SheetBox(title: pages.general_restartAsk) {
            ForEach(Array(atWork.enumerated()), id: \.offset) { work in
                let name = graph.team.agent(work.element.agentId).name
                DetailRow(title: pages.general_atWork(name, work.element.title), detail: pages.general_goesOn) {
                    EmptyView()
                }
            }
            Note(pages.general_restartText)
            Submit(text: pages.general_wait) { choose(atOnce: false) }
            PillButton(text: pages.general_now, wide: true) { choose(atOnce: true) }
        }
    }

    private func choose(atOnce: Bool) {
        tend(.restart(atOnce: atOnce))
        dismiss()
    }
}

/// The backup there is, one made now and the way back to one of those kept.
private struct BackupRow: View {
    @Environment(\.words) private var words
    @Environment(\.pages) private var pages
    @Environment(\.dismiss) private var dismiss
    let graph: Graph
    let backup: ServerBackup?
    let copied: String
    /// A backup was made: the settings are asked again.
    let made: () -> Void
    @State var failed = ""
    @State var restoring = false

    var body: some View {
        SheetBox(title: pages.settingsPage_groups["backup"] ?? "") {
            Failure(text: failed)
            Text(copied).letters().foregroundStyle(backup?.failed == true ? Tint.redInk : Tint.ink)
            Submit(text: pages.care_server_copyNow) {
                Task {
                    failed = await graph.refused(.backUp())
                    made()
                }
            }
            .accessibilityIdentifier("copyNow")
            PillButton(text: pages.copies_door, wide: true) { restoring = true }
                .accessibilityIdentifier("restoreBackup")
            PillButton(text: words.close, fill: .quiet, wide: true) { dismiss() }
        }
        .sheet(isPresented: $restoring) { BackupSheet(graph: graph, copies: backup?.copies ?? []) }
    }
}

private struct ZoneSheet: View {
    @Environment(\.words) private var words
    @Environment(\.pages) private var pages
    @Environment(\.dismiss) private var dismiss
    let time: ServerTime?
    let choose: (Command) -> Void
    @State var typed = ""

    var body: some View {
        let sought = typed.trimmingCharacters(in: .whitespaces)
        let found = TimeZone.knownTimeZoneIdentifiers.filter {
            sought.isEmpty || $0.replacingOccurrences(of: "_", with: " ").localizedCaseInsensitiveContains(sought)
        }
        SheetBox(title: pages.settingsPage_server_zone) {
            PillField(hint: pages.general_zone, text: $typed, leading: Icons.search)
                .accessibilityIdentifier("zoneSearch")
            OptionRow(text: pages.general_zoneAuto(zoneSaid(time?.zone, words.locale)), on: time?.fixed == nil) {
                pick(nil)
            }
            // Some hundreds: only what shows is made.
            LazyVStack(alignment: .leading, spacing: 0) {
                ForEach(found, id: \.self) { zone in
                    OptionRow(text: zone.replacingOccurrences(of: "_", with: " "), on: zone == time?.fixed) {
                        pick(zone)
                    }
                    .accessibilityIdentifier("zone-\(zone)")
                }
            }
            PillButton(text: words.close, fill: .quiet, wide: true) { dismiss() }
        }
    }

    private func pick(_ zone: String?) {
        choose(.setTimeZone(zone))
        dismiss()
    }
}

private enum RestOpened: String, Identifiable {
    case alone, old, happened, remove
    var id: String { rawValue }
}

/// What is used seldom: the bots paused, what the server does alone, what happened and the removal.
private struct RestSheet: View {
    @Environment(\.words) private var words
    @Environment(\.pages) private var pages
    @Environment(\.dismiss) private var dismiss
    let graph: Graph
    let settings: ServerSettings
    @State var leaving: OldChats?
    @State var failed = ""
    @State private var opened: RestOpened?

    private var paused: Bool { graph.team.workspace?.botsPaused == true }

    var body: some View {
        SheetBox(title: pages.settingsPage_server_rest) {
            Failure(text: failed)
            SwitchLine(
                label: pages.care_server_bots,
                on: Binding(
                    get: { !paused },
                    set: { on in Task { failed = await graph.refused(.setBotsPaused(!on)) } }),
                help: paused ? pages.care_server_pausedHelp : pages.care_server_pauseHelp)
            Divider()
            row(.alone, pages.care_alone_title, pages.settingsPage_server_aloneNote, "careAlone")
            row(.old, pages.settingsPage_groups["antigas"] ?? "", old, "oldChats")
            row(.happened, pages.care_happened_title, pages.settingsPage_server_historyNote, "happened")
            PillButton(text: pages.care_removing_open, fill: .danger, wide: true) { opened = .remove }
                .accessibilityIdentifier("removeServer")
            PillButton(text: words.close, fill: .quiet, wide: true) { dismiss() }
        }
        .task(id: opened) {
            let (found, _): (OldChats?, String) = await graph.answered(.leaving(), "leaving")
            leaving = found ?? leaving
        }
        .sheet(item: $opened) { sheet in
            switch sheet {
            case .alone: AloneSheet(graph: graph)
            case .old:
                SheetBox(title: pages.settingsPage_groups["antigas"] ?? "") {
                    LeavingCard(graph: graph, titled: false)
                    PillButton(text: words.close, fill: .quiet, wide: true) { opened = nil }
                        .accessibilityIdentifier("closeOld")
                }
            case .happened: HappenedSheet(graph: graph)
            case .remove: RemoveSheet(graph: graph, settings: settings)
            }
        }
    }

    private var old: String {
        guard let leaving else { return pages.settingsPage_loading }
        guard let months = leaving.months else { return pages.settingsPage_server_kept }
        return "\(pages.settingsPage_server_old): \(pages.leaving_months[String(months)] ?? "")"
    }

    private func row(_ sheet: RestOpened, _ title: String, _ note: String, _ id: String) -> some View {
        SettingsRow(title: title, note: note) { opened = sheet }
            .accessibilityIdentifier(id)
    }
}

/// What the server resolves by itself in the calm hour, with no bot in it.
private struct AloneSheet: View {
    @Environment(\.words) private var words
    @Environment(\.pages) private var pages
    @Environment(\.dismiss) private var dismiss
    let graph: Graph
    @State var care: CareAlone?
    @State var tools: ToolsInDay?
    @State var program: ServerProgram?
    @State var failed = ""

    var body: some View {
        SheetBox(title: pages.care_alone_title) {
            Failure(text: failed)
            if let care {
                SwitchLine(
                    label: pages.care_alone_title,
                    on: Binding(get: { care.on }, set: { set(on: $0, space: $0) }),
                    help: pages.care_alone_note)
                if care.on { parts(care) }
            } else if failed.isEmpty {
                Note(pages.settingsPage_loading)
            }
            PillButton(text: words.close, fill: .quiet, wide: true) { dismiss() }
                .accessibilityIdentifier("closeAlone")
        }
        .task {
            await ask(.careAlone())
            await others()
        }
    }

    @ViewBuilder
    private func parts(_ care: CareAlone) -> some View {
        // The image of a container is changed where it is run.
        if let program, !program.contained {
            SwitchLine(
                label: pages.care_alone_program,
                on: Binding(
                    get: { program.selfUpdate && program.atNight },
                    set: { on in Task { await update(on, program) } }),
                help: pages.care_alone_programHelp)
        }
        if let tools {
            SwitchLine(
                label: pages.care_alone_tools,
                on: Binding(get: { tools.on }, set: { on in Task { await hold(.setToolsInDay(on)) } }),
                help: pages.care_alone_toolsHelp)
        }
        SwitchLine(
            label: pages.care_alone_space,
            on: Binding(get: { care.space }, set: { set(on: true, space: $0) }),
            help: pages.care_alone_spaceHelp)
    }

    private func ask(_ command: Command) async {
        let (found, reason): (CareAlone?, String) = await graph.answered(command, "care")
        care = found ?? care
        failed = reason
    }

    private func hold(_ command: Command) async {
        let (found, reason): (ToolsInDay?, String) = await graph.answered(command, "care")
        tools = found ?? tools
        if !reason.isEmpty { failed = reason }
    }

    private func general(_ command: Command) async {
        let (found, reason): (General?, String) = await graph.answered(command, "general")
        program = found?.program ?? program
        if !reason.isEmpty { failed = reason }
    }

    private func others() async {
        await hold(.toolsInDay())
        await general(.general())
    }

    /// Turned on whole, the program and the tools come on with it.
    private func set(on: Bool, space: Bool) {
        Task {
            await ask(.setCareAlone(on: on, space: space))
            await others()
        }
    }

    private func update(_ on: Bool, _ program: ServerProgram) async {
        await general(.setSelfUpdate(on))
        if on && !program.atNight { await general(.setUpdates(atNight: true, test: program.test)) }
    }
}
