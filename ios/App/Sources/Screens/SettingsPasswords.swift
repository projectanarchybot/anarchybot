// The passwords of sites and the digital certificates the program fills for the bots, which never see them
// (web/src/sites/PasswordsCard.svelte and its dialogs). Nothing typed here is kept on the phone.
import AnarchyShared
import SwiftUI
import UniformTypeIdentifiers

/// The largest a certificate is, as the server takes it: a file far beyond is not even sent.
private let largestCertificate = 64 * 1024

/// A site has no kind, so the lines only take turns.
private let siteTones = ["yellow", "blue", "violet"]

struct SiteOpened: Identifiable {
    /// Nothing keeps one more.
    let kept: SavedSite?
    var id: String { kept?.id ?? "" }
}

struct CertificateOpened: Identifiable {
    let kept: SavedCertificate?
    var id: String { kept?.id ?? "" }
}

/// A password or a certificate about to be forgotten.
struct Forgotten: Identifiable {
    let id: String
    let title: String
    let text: String
    let command: Command
}

struct BroughtFile: Identifiable {
    let id = UUID()
    let passwords: [BroughtPassword]
}

struct PasswordsCard: View {
    @Environment(\.pages) private var pages
    @Environment(\.words) private var words
    let graph: Graph
    let kept: KeptForBots
    let change: @MainActor ([Command]) -> Void
    @State var site: SiteOpened?
    @State var certificate: CertificateOpened?
    @State var forgotten: Forgotten?
    @State var found: BroughtFile?
    @State var browsing = false
    @State var unreadable = false

    var body: some View {
        let drawn = drawing(of: .senhas)
        TitledCard(art: drawn.art, tone: drawn.tone, title: title(of: .senhas, pages)) {
            IconButton(art: Icons.plus, label: pages.sites_add, size: 44, drawn: 16) { site = SiteOpened(kept: nil) }
                .accessibilityIdentifier("addPassword")
        } content: {
            if unreadable { Failure(text: pages.sites_unreadable) }
            // A browser may have handed over hundreds: the ones out of sight are not built.
            LazyVStack(alignment: .leading, spacing: 10) {
                ForEach(Array(kept.sites.enumerated()), id: \.element.id) { place, one in
                    line(one, siteTones[place % siteTones.count])
                }
                ForEach(kept.certificates) { one in line(one) }
            }
            PillButton(text: pages.sites_certificate_add, wide: true) { certificate = CertificateOpened(kept: nil) }
                .accessibilityIdentifier("addCertificate")
            PillButton(text: pages.sites_bring, wide: true) { browsing = true }
                .accessibilityIdentifier("bringPasswords")
            Note(pages.sites_safe)
        }
        .fileImporter(isPresented: $browsing, allowedContentTypes: [.commaSeparatedText]) { result in
            guard let file = try? result.get() else { return }
            let read = text(of: file).flatMap(passwordsIn)
            unreadable = read == nil
            if let read { found = BroughtFile(passwords: read) }
        }
        .sheet(item: $site) { opened in
            PasswordSheet(graph: graph, kept: opened.kept, reload: { change([]) })
        }
        .sheet(item: $certificate) { opened in
            CertificateSheet(graph: graph, kept: opened.kept, reload: { change([]) })
        }
        .sheet(item: $found) { brought in
            BringSheet(
                graph: graph, found: brought.passwords, reload: { change([]) },
                chosen: Set(brought.passwords.filter { !isBank($0.site) }))
        }
        .sheet(item: $forgotten) { one in
            Confirm(title: one.title, text: one.text, confirm: pages.sites_forget) { change([one.command]) }
        }
    }

    private func text(of file: URL) -> String? {
        let opened = file.startAccessingSecurityScopedResource()
        defer { if opened { file.stopAccessingSecurityScopedResource() } }
        return try? String(contentsOf: file, encoding: .utf8)
    }

    private func numeric(_ at: Int64) -> String {
        Date(timeIntervalSince1970: Double(at) / 1000).formatted(
            .dateTime.day(.twoDigits).month(.twoDigits).year().locale(Locale(identifier: graph.choices.language)))
    }

    private func line(_ one: SavedSite, _ tone: String) -> some View {
        let name = shortSite(one.site)
        let use = one.agentIds.isEmpty ? pages.sites_unused : pages.sites_usedBy(graph.botNames(one.agentIds))
        let what = [one.user, one.hasKey ? pages.sites_keptCode : ""].filter { !$0.isEmpty }
        let detail = what.isEmpty ? use : "\(words.listed(what)), \(use)"
        let last = one.used.map { used in
            [pages.sites_lastUsed(words.since(used.at)), used.bot, used.conversation]
                .compactMap { $0 }.joined(separator: " · ")
        }
        return KeptLine(
            art: Icons.globe, tone: tone, title: name,
            detail: [detail, last].compactMap { $0 }.joined(separator: "\n"), menu: pages.sites_more(name),
            choices: [
                Choice(name: pages.sites_edit) { site = SiteOpened(kept: one) },
                Choice(name: pages.sites_forget, danger: true) {
                    forgotten = Forgotten(
                        id: one.id, title: pages.sites_forgetTitle(name), text: pages.sites_forgetText,
                        command: .removeSitePassword(one.id))
                },
            ])
    }

    private func line(_ one: SavedCertificate) -> some View {
        let day = numeric(one.until)
        let kind = [["person": "e-CPF", "company": "e-CNPJ"][one.holder], one.number]
            .compactMap { $0 }.filter { !$0.isEmpty }.joined(separator: " ")
        let valid =
            Double(one.until) < Date().timeIntervalSince1970 * 1000
            ? pages.sites_certificate_expired(day) : pages.sites_certificate_validUntil(day)
        let use =
            one.agentIds.isEmpty
            ? pages.sites_certificate_unused : pages.sites_certificate_usedBy(graph.botNames(one.agentIds))
        let last = one.used.map { pages.sites_certificate_lastUse(shortSite($0.site), numeric($0.at)) }
        let first = [kind, valid, use].filter { !$0.isEmpty }.joined(separator: " · ")
        return KeptLine(
            art: Icons.shield, tone: "green", title: one.name,
            detail: [first, last].compactMap { $0 }.joined(separator: "\n"), menu: pages.sites_more(one.name),
            choices: [
                Choice(name: pages.sites_edit) { certificate = CertificateOpened(kept: one) },
                Choice(name: pages.sites_forget, danger: true) {
                    forgotten = Forgotten(
                        id: one.id, title: pages.sites_certificate_forgetTitle(one.name),
                        text: pages.sites_certificate_forgetText, command: .removeCertificate(one.id))
                },
            ])
    }
}

private struct PasswordSheet: View {
    @Environment(\.pages) private var pages
    let graph: Graph
    let kept: SavedSite?
    let reload: @MainActor () -> Void
    @State var site = ""
    @State var user = ""
    /// Lives only while the sheet is open.
    @State var password = ""
    @State var codeKey = ""
    @State var byMail = false
    @State var askEach = false
    @State var agentIds: [String] = []

    var body: some View {
        let mailbox = graph.team.answer(Questions.mailAccounts)
        AskingForm(
            graph: graph, title: kept == nil ? pages.sites_add : pages.sites_change, submit: pages.sites_keepIt,
            ready: !site.trimmingCharacters(in: .whitespaces).isEmpty && (kept != nil || !password.isEmpty),
            kept: reload, commands: asked
        ) { _ in
            field(pages.sites_site, $site, keyboard: .URL)
            field(pages.sites_user, $user, keyboard: .emailAddress)
            field(pages.sites_password, $password, hint: kept == nil ? nil : pages.keepEmpty, secret: true)
            field(pages.sites_codeKey, $codeKey, hint: pages.sites_codeKeyEmpty, secret: true)
            Note(pages.sites_codeKeyHelp)
            SwitchLine(
                label: pages.sites_byMail, on: $byMail,
                help: mailbox?.isEmpty == true ? pages.sites_noMailbox : pages.sites_byMailHelp
            )
            .disabled((mailbox ?? []).isEmpty && !byMail)
            SwitchLine(label: pages.sites_askEach, on: $askEach, help: pages.sites_askEachHelp)
            WhoUses(graph: graph, title: pages.sites_who, chosen: $agentIds)
        }
        .task { graph.tell { $0.read(Questions.mailAccounts) } }
        .onAppear {
            guard let kept else { return }
            site = shortSite(kept.site)
            user = kept.user
            codeKey = kept.hasKey ? keptCodeKey : ""
            byMail = kept.byMail
            askEach = kept.askEach
            agentIds = kept.agentIds
        }
    }

    private func asked() -> [Command] {
        [
            .putSitePassword(
                SiteEntry(
                    id: kept?.id ?? newId(), site: site.trimmingCharacters(in: .whitespaces), user: user,
                    password: password, agentIds: agentIds, byMail: byMail, askEach: askEach),
                codeKey: codeKeySent(codeKey, kept: kept?.hasKey == true))
        ]
    }

    @ViewBuilder
    private func field(
        _ name: String, _ text: Binding<String>, hint: String? = nil, keyboard: UIKeyboardType = .default,
        secret: Bool = false
    ) -> some View {
        FieldLabel(name)
        PillField(hint: hint ?? name, asks: name, text: text, keyboard: keyboard, secret: secret)
            .textInputAutocapitalization(.never)
            .autocorrectionDisabled()
            .accessibilityIdentifier(name)
    }
}

private struct CertificateSheet: View {
    @Environment(\.pages) private var pages
    let graph: Graph
    /// With one, only who may use it changes.
    let kept: SavedCertificate?
    let reload: @MainActor () -> Void
    @State var file: Data?
    @State var name = ""
    /// Lives only while the sheet is open.
    @State var password = ""
    @State var agentIds: [String] = []
    @State var browsing = false

    var body: some View {
        AskingForm(
            graph: graph, title: kept == nil ? pages.sites_certificate_title : pages.sites_certificate_change,
            submit: pages.sites_keepIt, ready: kept != nil || file != nil, kept: reload,
            commands: asked, sent: send
        ) { _ in
            if kept == nil {
                PillButton(text: name.isEmpty ? pages.sites_certificate_file : name, wide: true) { browsing = true }
                    .accessibilityIdentifier("certificateFile")
                FieldLabel(pages.sites_certificate_password)
                PillField(hint: pages.sites_certificate_password, text: $password, secret: true)
            }
            WhoUses(graph: graph, title: pages.sites_who, chosen: $agentIds)
        }
        .fileImporter(isPresented: $browsing, allowedContentTypes: [.pkcs12]) { result in
            guard let url = try? result.get() else { return }
            let opened = url.startAccessingSecurityScopedResource()
            defer { if opened { url.stopAccessingSecurityScopedResource() } }
            file = try? Data(contentsOf: url)
            name = url.lastPathComponent
        }
        .onAppear { agentIds = kept?.agentIds ?? [] }
    }

    private func asked() -> [Command] {
        [.putCertificate(id: kept?.id ?? newId(), file: file, password: password, agentIds: agentIds)]
    }

    /// The server takes the command and says in the answer what is wrong with the file.
    private func send(_ command: Command) async -> String {
        if let file, file.count > largestCertificate { return pages.sites_certificate_problems["tooBig"] ?? "" }
        let (found, why): (KeptForBots?, String) = await graph.answered(command, "kept")
        return found?.certificateProblem.flatMap { pages.sites_certificate_problems[$0] } ?? why
    }
}

private struct BringSheet: View {
    @Environment(\.pages) private var pages
    let graph: Graph
    let found: [BroughtPassword]
    let reload: @MainActor () -> Void
    @State var chosen: Set<BroughtPassword>
    @State var search = ""

    private var shown: [BroughtPassword] {
        let typed = search.trimmingCharacters(in: .whitespaces)
        if typed.isEmpty { return found }
        return found.filter { "\($0.site) \($0.user)".localizedCaseInsensitiveContains(typed) }
    }

    private func asked() -> [Command] { [.importSitePasswords(found.filter { chosen.contains($0) })] }

    var body: some View {
        AskingForm(
            graph: graph, title: pages.sites_which, submit: pages.sites_bringSome(chosen.count),
            ready: !chosen.isEmpty, kept: reload, commands: asked
        ) { _ in
            PillField(hint: pages.sites_searchAll(found.count), text: $search, leading: Icons.search)
            LazyVStack(alignment: .leading, spacing: 0) {
                ForEach(shown, id: \.self) { one in
                    CheckLine(
                        name: one.site, on: chosen.contains(one),
                        detail: isBank(one.site) ? pages.sites_bank : one.user
                    ) { on in
                        if on { chosen.insert(one) } else { chosen.remove(one) }
                    }
                }
            }
            Note(pages.sites_onlyChosen)
        }
    }
}
