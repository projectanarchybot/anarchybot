// The accounts of Claude Code and Codex, as the Android Accounts.kt: signed in, changed and left, and their
// programs installed, updated and repaired.
import AnarchyShared
import SafariServices
import SwiftUI

/// How often the server is asked how an installation goes, and how a sign-in goes.
private let installEvery = Duration.milliseconds(700)
private let entryEvery = Duration.seconds(1)

struct AccountsCard: View {
    @Environment(\.words) var words
    @Environment(\.pages) var pages
    let graph: Graph
    let settings: ServerSettings
    /// Does it and asks for the settings again.
    let change: @MainActor ([Command]) -> Void
    @State private var news: ProgramNews?
    @State private var failed = ""
    @State private var ran = false
    @State private var entering: ProviderAccount?
    @State private var opened: ProviderAccount?
    /// Chosen in the sheet of the account, which has to leave before the way in can rise.
    @State private var next: ProviderAccount?

    /// Where only API keys are taken, nothing is signed in or installed from here.
    private var signsIn: Bool { settings.accounts.contains { $0.command != nil } }
    private var installing: Installation? { news?.installing.flatMap { toolNames[$0.id] == nil ? nil : $0 } }
    private var running: Bool { installing != nil && installing?.failed == nil }

    var body: some View {
        Card {
            Title(pages.settingsPage_groups["modelos"] ?? "", size: Letters.s16)
                .accessibilityIdentifier("accounts")
            Failure(text: failed)
            ForEach(settings.accounts) { account in row(account) }
            if signsIn { newer }
        }
        .task(id: signsIn) { if signsIn { await ask(.tools(look: true)) } }
        .task(id: running) {
            if running {
                ran = true
                while running, (try? await Task.sleep(for: installEvery)) != nil {
                    await ask(.tools(look: false))
                }
            } else if ran {
                // What the installation changed is in the settings.
                ran = false
                change([])
            }
        }
        .sheet(item: $entering) {
            change([])
        } content: { account in
            EnterSheet(graph: graph, account: account).environment(\.isEnabled, true)
        }
        .sheet(item: $opened) {
            entering = next
            next = nil
            change([])
        } content: { account in
            AccountSheet(graph: graph, account: account) { next = account }
                .environment(\.isEnabled, true)
        }
    }

    @ViewBuilder
    private func row(_ account: ProviderAccount) -> some View {
        let program = settings.engines.first { $0.engine == account.engine }
        let own = installing.flatMap { account.chosen && $0.id == account.engine ? $0 : nil }
        let name = title(of: account, pages)
        let tappable = signsIn && account.account != "included"
        let open: (() -> Void)? = tappable ? { opened = account } : nil
        DetailRow(title: name, detail: detail(of: account, program, own, signsIn: signsIn, pages)) {
            BrandMark(brand: brandOf(account.engine)) { Tile(art: Icons.cpu, tone: "blue", size: 36) }
        } end: {
            end(account, deed(of: account, program, own, signsIn: signsIn), name)
        }
        .opening(open)
        .accessibilityIdentifier("account-\(account.engine)")
        if let own, own.failed == nil {
            Meter(part: own.step == "download" ? Double(own.percent) / 100 : 1, tone: Tint.blue)
        }
    }

    @ViewBuilder
    private func end(_ account: ProviderAccount, _ deed: AccountDeed, _ name: String) -> some View {
        switch deed {
        case .retry: button(pages.otherTools_retry, name) { await ask(.installTool(account.engine)) }
        case .stop: button(pages.otherTools_stop, name, fill: .quiet) { await ask(.stopInstalling()) }
        case .repair: button(pages.accounts_repair, name) { await ask(.installTool(account.engine)) }
        case .install: button(pages.otherTools_install, name) { await ask(.installTool(account.engine)) }
        case .enter: button(pages.otherTools_enter, name) { entering = account }
        case .noLogin: Tag(pages.accounts_noLogin)
        case .noKey: Tag(pages.accounts_noKey)
        case .inUse: Tag(pages.accounts_inUse, ink: Tint.greenInk)
        case .ready: Tag(pages.accounts_ready)
        }
    }

    /// The newer versions of the two programs, apart from the one being installed.
    private var newer: some View {
        ForEach((news?.programs ?? []).filter { $0.engine != installing?.id }, id: \.engine) { one in
            let name = toolNames[one.engine] ?? one.engine
            let now = settings.engines.first { $0.engine == one.engine }?.version ?? ""
            DetailRow(title: name, detail: pages.accounts_newer(now, one.newer)) {
                BrandMark(brand: brandOf(one.engine)) { Tile(art: Icons.cpu, tone: "blue", size: 36) }
            } end: {
                button(pages.otherTools_update, name) { await ask(.updateTool(one.engine)) }
            }
        }
    }

    /// A button at the end of a row, which VoiceOver reads with whose it is.
    private func button(
        _ text: String, _ of: String, fill: Fill = .outline, act: @escaping @MainActor () async -> Void
    ) -> some View {
        PillButton(text: text, fill: fill, height: 44) { Task { await act() } }
            .accessibilityLabel("\(text): \(of)")
    }

    private func ask(_ command: Command) async {
        let (found, reason): (ProgramNews?, String) = await graph.answered(command, "tools")
        news = found ?? news
        failed = reason
    }
}

/// What is done with an account: another in its place, or out.
private struct AccountSheet: View {
    @Environment(\.words) var words
    @Environment(\.pages) var pages
    @Environment(\.dismiss) var dismiss
    let graph: Graph
    let account: ProviderAccount
    let enter: () -> Void
    @State private var failed = ""

    var body: some View {
        SheetBox(title: title(of: account, pages)) {
            Failure(text: failed)
            if account.account == "login" && account.command != nil {
                PillButton(text: pages.accounts_switchAccount, wide: true, action: signIn)
                PillButton(text: pages.accounts_leave, fill: .quiet, wide: true) { done(.accountLeave(account.id)) }
                    .accessibilityIdentifier("accountLeave")
                Text(pages.accounts_leaveNote).letters(Letters.s13).foregroundStyle(Tint.muted)
            } else if account.account == nil && account.command != nil {
                PillButton(text: pages.otherTools_enter, wide: true, action: signIn)
            }
            if !account.chosen {
                PillButton(text: pages.accounts_use, wide: true) { done(.useAccount(account.id)) }
                    .accessibilityIdentifier("accountUse")
            }
            PillButton(text: words.close, fill: .quiet, wide: true) { dismiss() }
        }
    }

    private func signIn() {
        enter()
        dismiss()
    }

    private func done(_ command: Command) {
        Task {
            failed = await graph.refused(command)
            if failed.isEmpty { dismiss() }
        }
    }
}

private struct Site: Identifiable {
    let id: URL
}

/// Signing one account in, on the page of its maker.
struct EnterSheet: View {
    @Environment(\.words) var words
    @Environment(\.pages) var pages
    @Environment(\.dismiss) var dismiss
    let graph: Graph
    let account: ProviderAccount
    @State private var entry: AccountEntry?
    /// The server keeps none any more, as after it started again.
    @State private var gone = false
    @State private var failed = ""
    @State private var code = ""
    @State private var begun = false
    @State private var page: Site?

    private var going: Bool { entry?.step == "waiting" || entry?.step == "checking" }
    private var asking: Bool { going || entry?.step == "starting" }

    var body: some View {
        SheetBox(title: pages.entry_title(engineNames[account.engine] ?? account.engine)) {
            Failure(text: failed)
            if let why = gone ? "other" : entry?.failure {
                lost(why)
            } else if let entry, going {
                steps(entry)
            } else if failed.isEmpty {
                Text(pages.entry_starting).letters(Letters.s13).foregroundStyle(Tint.muted)
            }
            PillButton(text: words.cancel, fill: .quiet, wide: true) { dismiss() }
        }
        .task {
            if begun { return }
            begun = true
            await enter()
        }
        .task(id: asking) {
            while asking, (try? await Task.sleep(for: entryEvery)) != nil {
                await ask(.accountEntry(account.id))
            }
        }
        .onChange(of: entry?.step) { if entry?.step == "done" { dismiss() } }
        // However it is left, the server is told to let go of it.
        .onDisappear {
            Task { _ = await graph.refused(.accountStop(account.id)) }
        }
        .sheet(item: $page) { site in
            Browser(url: site.id).ignoresSafeArea()
        }
    }

    @ViewBuilder
    private func lost(_ failure: String) -> some View {
        let spent = failure == "code" || failure == "expired"
        Icon(art: Icons.triangleAlert, ink: Tint.orange, size: 32)
        Text(spent ? pages.entry_spent : pages.entry_failed).letters(Letters.s15, .semibold)
        Text(why(failure, spent: spent)).letters(Letters.s13).foregroundStyle(Tint.muted)
        if let at = entry?.setting, let url = URL(string: at), url.scheme == "https" {
            PillButton(text: pages.entry_openSetting, wide: true) { page = Site(id: url) }
        }
        PillButton(text: pages.entry_again, wide: true) { Task { await enter() } }
    }

    private func why(_ failure: String, spent: Bool) -> String {
        if spent { return pages.entry_spentText }
        return switch failure {
        case "refused": pages.entry_refused(account.engine)
        case "network": pages.entry_network
        case "missing": pages.entry_missing
        case "old": pages.entry_old
        default: pages.entry_other
        }
    }

    @ViewBuilder
    private func steps(_ entry: AccountEntry) -> some View {
        if account.engine == "claude" {
            Step(number: 1, text: pages.entry_claudeFirst)
            open(entry.address)
            Step(number: 2, text: pages.entry_claudeSecond)
            // The one thing the person still brings back: the code the page itself shows.
            PillField(hint: pages.entry_code, text: $code, secret: true)
                .accessibilityIdentifier("accountCode")
            Submit(text: pages.entry_enter) {
                Task { await ask(.accountCode(account.id, code.trimmingCharacters(in: .whitespacesAndNewlines))) }
            }
            .disabled(code.trimmingCharacters(in: .whitespaces).isEmpty || entry.step != "waiting")
        } else {
            CodeSteps(entry: entry) { page = Site(id: $0) }
        }
    }

    /// The page of the maker, in the sheet of the system, and the app goes on by itself when it answers.
    @ViewBuilder
    private func open(_ address: String?) -> some View {
        if let address, let url = URL(string: address), url.scheme == "https" {
            PillButton(text: pages.entry_open(siteOf(address)), height: 44, wide: true) { page = Site(id: url) }
        }
    }

    private func enter() async {
        code = ""
        entry = nil
        gone = false
        await ask(.accountEnter(account.id))
    }

    private func ask(_ command: Command) async {
        let (found, reason): (AccountEntry?, String) = await graph.answered(command, "entry")
        failed = reason
        if reason.isEmpty {
            gone = found == nil
            entry = found
        }
    }
}

/// The code the maker gives: carried to its page by the address, or copied by the button that opens it.
struct CodeSteps: View {
    let entry: AccountEntry
    let open: (URL) -> Void
    @Environment(\.pages) private var pages

    var body: some View {
        let theirs = entry.code ?? ""
        Step(number: 1, text: entry.codeCarried ? pages.entry_codeCarried : pages.entry_codePaste)
        Text(theirs).letters(Letters.s18, .semibold, mono: true).textSelection(.enabled)
            .frame(maxWidth: .infinity, alignment: .leading)
            .padding(16)
            .boxed(radius: 14, fill: Tint.field)
        if let address = entry.address, let url = URL(string: address), url.scheme == "https" {
            let site = siteOf(address)
            PillButton(
                text: entry.codeCarried ? pages.entry_open(site) : pages.entry_copyOpen(site), height: 44, wide: true
            ) {
                if !entry.codeCarried { copyHere(theirs) }
                open(url)
            }
        }
        Text(pages.entry_codexNote).letters(Letters.s13).foregroundStyle(Tint.muted)
    }
}

private struct Step: View {
    let number: Int
    let text: String

    var body: some View {
        HStack(spacing: 12) {
            Text(String(number)).letters(Letters.s13, .semibold)
                .frame(minWidth: 24, minHeight: 24)
                .background(Tint.field, in: Circle())
            Text(text).letters().frame(maxWidth: .infinity, alignment: .leading)
        }
        .accessibilityElement(children: .combine)
    }
}

private struct Browser: UIViewControllerRepresentable {
    let url: URL

    func makeUIViewController(context _: Context) -> SFSafariViewController {
        SFSafariViewController(url: url)
    }

    func updateUIViewController(_: SFSafariViewController, context _: Context) {}
}
