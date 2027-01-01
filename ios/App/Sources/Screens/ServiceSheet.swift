// The page of a service: what it is for, whose the account is, which bots use it and how far each goes, as
// web/src/shop/ServiceDialog.svelte. Signing in is on the sheet of the system, which comes back by itself.
import AnarchyShared
import AuthenticationServices
import SwiftUI

/// What each bot may do with a linked service, from nothing to all of it.
private let levels = ["none", "reads", "asks", "does"]
private let revokeAtGoogle = "https://myaccount.google.com/permissions"
/// What is linked on the web alone: a key, a bot of a chat, what runs on the computer of the server.
private let onTheWeb: Set = ["key", "vault", "chat", "local"]
private let hereToo: Set = ["browser", "open", "app"]
/// A sign-in open for this long is offered to be begun again.
private let slowAfter = Duration.seconds(600)

/// How a service stands, said under its name, and in what ink.
private struct Said {
    let text: String
    var ink = Tint.muted
}

/// The service the sheet is of, with what is known of it.
private struct Page {
    let service: ListedService
    let services: [ListedService]
    let settings: StoreSettings?
    let connector: Connector?
    let words: [String]
    let data: ShopData
    let tongue: String

    var standing: ServiceStanding { standingIn(service, services, settings) }

    /// The accounts of E-mail or of Agenda that already are of Google, for the part that goes into them.
    var accounts: [GoogleAccount] {
        guard service.enters == "app", let google = settings?.google else { return [] }
        return service.key == "google-gmail" ? google.mail : google.calendar
    }

    var elsewhere: Bool {
        onTheWeb.contains(service.enters)
            || service.registration.map { wanted in
                !(settings?.registrations.contains { $0.provider == wanted } ?? false)
            } ?? false
    }

    var down: Bool { settings?.store?.down.contains(service.key) ?? false }

    func status(_ pages: any PageWords) -> Said {
        if let listing = connector?.listing ?? (down ? "down" : nil) {
            return Said(
                text: pages.shop_listing[listing] ?? "", ink: listing == "unchecked" ? Tint.muted : Tint.redInk)
        }
        guard let connector else {
            if let signed = accounts.first(where: \.signedIn) {
                return Said(text: pages.shop_signedAs(signed.name), ink: Tint.greenInk)
            }
            if let used = accounts.first { return Said(text: pages.shop_withPassword(used.name)) }
            return standing == .off
                ? Said(text: pages.shop_official(service.name))
                : Said(text: pages.shop_isLinked, ink: Tint.greenInk)
        }
        switch standing {
        case .ended: return Said(text: pages.shop_enterAgain, ink: Tint.redInk)
        case .unfinished: return Said(text: pages.shop_unfinished)
        case .wrong: return Said(text: pages.connectors_errors[connector.error ?? ""] ?? "", ink: Tint.redInk)
        default:
            return Said(text: connector.mine ? pages.shop_linkedMine : pages.shop_linkedHouse, ink: Tint.greenInk)
        }
    }
}

struct ServiceSheet: View {
    @Environment(\.words) var words
    @Environment(\.pages) var pages
    @Environment(\.openURL) var openURL
    @Environment(\.webAuthenticationSession) var signIn
    let graph: Graph
    let way: Way
    let key: String
    @State var data: ShopData?
    @State private var house = false
    @State private var chosen: [String: String] = [:]
    @State private var about = false
    @State private var saving = false
    @State private var refused = ""

    private var linking: Linking { graph.linking }

    var body: some View {
        let page = found
        SheetBox(title: page?.service.name ?? "") {
            if let page {
                content(page)
            } else {
                Text(pages.settingsPage_loading).letters().foregroundStyle(Tint.muted)
            }
        }
        .followingStore(graph, $data)
        // Back from the page of the service: nothing is left to wait for.
        .onChange(of: page?.standing) { _, now in
            if now == .linked && (linking.step == .slow || linking.step == .closed) { linking.open(key) }
        }
        .task(id: linking.step) {
            guard linking.step == .waiting, (try? await Task.sleep(for: slowAfter)) != nil else { return }
            linking.linger()
        }
    }

    private var found: Page? {
        guard let data else { return nil }
        let settings = graph.team.storeSettings
        let services = data.table.services.withList(settings?.store)
        guard let service = services.first(where: { $0.key == key }) else { return nil }
        let tongue = graph.choices.language
        return Page(
            service: service, services: services, settings: settings,
            connector: linkOf(service, settings?.connectors ?? []), words: service.said(in: tongue, data.said),
            data: data, tongue: tongue)
    }

    private var participates: Bool { !graph.team.watches }

    private func mayChange(_ page: Page) -> Bool {
        participates && (page.connector.map { $0.mine || graph.team.who.manages } ?? true)
    }

    private var waiting: Bool { [.waiting, .slow, .closed].contains(linking.step) }

    private var failed: String {
        switch linking.failure {
        case .refused(let reason): words.refused(reason)
        case .unreachable: words.unreachable
        case nil: ""
        }
    }

    @ViewBuilder
    private func content(_ page: Page) -> some View {
        let status = page.status(pages)
        HStack(spacing: 14) {
            ServiceMark(service: page.service, size: 60)
            VStack(alignment: .leading, spacing: 2) {
                Text(page.words.first ?? "").letters(Letters.s15, .medium)
                Note(status.text, ink: status.ink).accessibilityIdentifier("serviceStatus")
            }
            .frame(maxWidth: .infinity, alignment: .leading)
        }
        Failure(text: refused)
        Failure(text: failed)
        if linking.step == .slow { Failure(text: pages.shop_slow) }
        if waiting {
            Text(pages.shop_finish(page.service.name)).letters(Letters.s15, .semibold)
            if linking.step != .waiting {
                if linking.step == .closed { Note(pages.shop_closed) }
                PillButton(text: pages.shop_tryAgain) { retry(page) }.accessibilityIdentifier("serviceRetry")
            }
        } else {
            details(page)
        }
        foot(page)
    }

    @ViewBuilder
    private func details(_ page: Page) -> some View {
        if page.standing == .ended {
            let bots = (page.connector?.bots ?? []).map { graph.team.agent($0.agentId).name }.filter { !$0.isEmpty }
            let without = bots.isEmpty ? "" : " " + pages.shop_without(bots.joined(separator: ", "))
            Text(pages.shop_ended(page.service.name) + without).letters()
        }
        if linking.step == .unwelcome { Text(pages.shop_unwelcome).letters() }
        if linking.step == .atTheComputer { AtTheComputer(graph: graph, name: page.service.name) }
        if let connector = page.connector, page.standing == .linked {
            whoUses(connector, page)
            if page.service.money { Aside(art: Icons.wallet, text: pages.shop_moneyAsks) }
        } else if page.standing != .ended && page.words.count > 1 {
            Text(page.words[1]).letters()
        }
        if page.service.middle { Aside(art: Icons.shield, text: pages.shop_middleWarning(page.service.name)) }
        if page.service.enters == "parts" { parts(page) }
        if page.elsewhere {
            Aside(art: Icons.globe, text: words.app_fillInBrowser)
            if let origin = graph.session?.server.origin {
                PillButton(text: pages.shop_openSite("anarchy")) { open("\(origin)/#/prontos") }
            }
        }
        if page.accounts.contains(where: \.signedIn) {
            Note(page.service.key == "google-gmail" ? pages.shop_removedInMail : pages.shop_removedInAgenda)
        }
        if page.service.registration == "google" && page.standing != .off {
            Note(pages.shop_revoke)
            PillButton(text: pages.shop_revokeLink, fill: .quiet) { open(revokeAtGoogle) }
        }
        if participates && page.words.count > 2 { requests(page) }
        if page.connector == nil && participates && !page.elsewhere && hereToo.contains(page.service.enters)
            && page.service.enters != "app"
        {
            if graph.team.who.manages {
                Text(pages.shop_whose).letters(Letters.s15, .semibold)
                Segmented(
                    name: pages.shop_whose,
                    options: [("mine", pages.shop_onlyMine), ("house", pages.shop_house)],
                    chosen: house ? "house" : "mine"
                ) { house = $0 == "house" }
            }
            let said = page.service.enters == "browser" ? pages.shop_signsIn(page.service.name) : pages.shop_opens
            Aside(art: Icons.shield, text: said)
        }
        if about {
            PillButton(text: pages.shop_website) { open(page.service.site) }
            if let privacy = page.service.privacy { PillButton(text: pages.shop_privacy) { open(privacy) } }
        }
    }

    @ViewBuilder
    private func whoUses(_ connector: Connector, _ page: Page) -> some View {
        Text(pages.shop_who).letters(Letters.s15, .semibold)
        if graph.team.bots.isEmpty { Note(pages.shop_noBots) }
        ForEach(graph.team.bots) { bot in
            let level = chosen[bot.id] ?? connector.bots.first { $0.agentId == bot.id }?.level ?? "none"
            Faced(bot: bot, size: 36) {
                Text(bot.name).letters(Letters.s15, .medium).lineLimit(2)
                if mayChange(page) {
                    Pick(
                        name: pages.shop_levelOf(bot.name),
                        options: levels.map { ($0, pages.shop_levels[$0] ?? "") }, chosen: level
                    ) { chosen[bot.id] = $0 }
                } else {
                    Note(pages.shop_levels[level] ?? "")
                }
            }
        }
    }

    @ViewBuilder
    private func parts(_ page: Page) -> some View {
        Text(pages.shop_parts).letters(Letters.s15, .semibold)
        ForEach(page.services.parts(of: page.service)) { part in
            ServiceRow(
                service: part, about: part.said(in: page.tongue, page.data.said).first ?? "",
                standing: standingIn(part, page.services, page.settings)
            ) { linking.open(part.key) }
        }
    }

    @ViewBuilder
    private func requests(_ page: Page) -> some View {
        Text(pages.shop_tryAsking).letters(Letters.s15, .semibold)
        ForEach(Array(page.words.dropFirst(2)), id: \.self) { request in
            Button {
                let bot = page.connector?.bots.first?.agentId
                linking.close()
                if let bot {
                    way.go(.begin(bot, request))
                } else {
                    way.ask(graph.team, request)
                }
            } label: {
                HStack(spacing: 10) {
                    Text(request).letters().frame(maxWidth: .infinity, alignment: .leading)
                    Icon(art: Icons.arrowUp, ink: Tint.muted, size: 16)
                }
                .padding(.horizontal, 14)
                .padding(.vertical, 8)
                .frame(minHeight: 48)
                .background(Tint.field, in: RoundedRectangle(cornerRadius: 16))
            }
            .buttonStyle(.plain)
        }
    }

    /// What the button at the foot does, when it does anything.
    private func primary(_ page: Page) -> (text: String, action: () -> Void)? {
        let begin = { start(page) }
        if waiting || page.elsewhere || !hereToo.contains(page.service.enters) { return nil }
        if page.service.enters == "app" {
            return participates && !page.accounts.contains(where: \.signedIn) ? (pages.shop_link, begin) : nil
        }
        if !mayChange(page) { return nil }
        if page.standing == .linked, let connector = page.connector {
            let changed = changedLevels(connector.bots, chosen)
            if connector.listing == "moved" && changed.isEmpty { return (pages.shop_enterAgainNow, begin) }
            return (
                words.form_save,
                {
                    if changed.isEmpty {
                        linking.close()
                    } else {
                        change(.setServiceLevels(connector.id, changed))
                    }
                }
            )
        }
        if page.connector == nil && page.down { return nil }
        if linking.step == .slow || page.standing == .wrong { return (pages.shop_tryAgain, begin) }
        switch standingOf(page.connector) {
        case .ended: return (pages.shop_enterAgainNow, begin)
        case .unfinished: return (pages.shop_enter, begin)
        default: return (pages.shop_link, begin)
        }
    }

    @ViewBuilder
    private func foot(_ page: Page) -> some View {
        let busy = saving || linking.step == .busy
        if let primary = primary(page) {
            Submit(text: primary.text, action: primary.action)
                .disabled(busy)
                .accessibilityIdentifier("serviceGo")
        }
        if let connector = page.connector, mayChange(page) {
            PillButton(text: pages.shop_unlink, fill: .quiet, wide: true) { change(.unlinkService(connector.id)) }
                .disabled(busy)
                .accessibilityIdentifier("serviceUnlink")
        } else if page.connector == nil && !waiting {
            PillButton(text: pages.shop_site, fill: .quiet, wide: true) { about.toggle() }
        }
        PillButton(text: words.cancel, fill: .quiet, wide: true) { linking.close() }
    }

    private func start(_ page: Page) {
        guard let session = graph.session else { return }
        // Signing in again keeps whose the account is.
        let forHouse = page.connector.map { !$0.mine } ?? house
        Task {
            await linking.start(session, house: forHouse) { url in
                try? await signIn.authenticate(using: url, callbackURLScheme: "anarchybot")
            }
        }
    }

    /// A sign-in that was closed or is slow is begun again from the start.
    private func retry(_ page: Page) {
        linking.open(key)
        start(page)
    }

    private func open(_ address: String) {
        if let url = URL(string: address) { openURL(url) }
    }

    /// A change the server takes now or refuses, and the sheet closes once taken.
    private func change(_ command: Command) {
        guard let session = graph.session, !saving else { return }
        saving = true
        refused = ""
        Task {
            let reason = await session.refusal(command)
            saving = false
            if let reason {
                refused = words.refused(reason)
            } else {
                await session.readStore()
                linking.close()
            }
        }
    }
}

/// `name` is linked only at the computer of the server: said so, with a notice to take along.
private struct AtTheComputer: View {
    @Environment(\.words) var words
    @Environment(\.pages) var pages
    let graph: Graph
    let name: String
    @State private var told = false
    @State private var failure = ""

    var body: some View {
        Text(pages.connectors_atTheComputer).letters()
        Failure(text: failure)
        if told {
            Note(pages.connectors_told)
        } else {
            PillButton(text: pages.connectors_tellComputer) {
                guard let session = graph.session else { return }
                Task {
                    if let reason = await session.refusal(.askAtTheComputer(name)) {
                        failure = words.refused(reason)
                    } else {
                        told = true
                    }
                }
            }
        }
    }
}

/// The page of a service rises over whatever screen asked for it.
struct ServiceOpened: ViewModifier {
    let graph: Graph
    let way: Way

    func body(content: Content) -> some View {
        content.sheet(
            isPresented: Binding(get: { graph.linking.opened != nil }, set: { if !$0 { graph.linking.close() } })
        ) {
            if let key = graph.linking.opened { ServiceSheet(graph: graph, way: way, key: key).id(key) }
        }
    }
}
