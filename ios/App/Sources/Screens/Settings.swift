// The way into the settings: the search, then each section with how it stands, the person's own before the
// server's (web/src/settings/SectionList.svelte).
import AnarchyShared
import SwiftUI

struct Settings: View {
    @Environment(\.words) var words
    @Environment(\.pages) var pages
    let graph: Graph
    let way: Way
    @State var typed = ""
    /// What the server answered of what the lines say; until then each says what its section is about.
    @State var server: ServerSettings?
    @State var offering: Offering?
    /// How many rules of the person there are, and how many things go without asking.
    @State var rules: Int?
    @State var leaves: Int?
    /// Whether the server was looked over and nothing was found wrong with it.
    @State var fine = false

    var body: some View {
        let who = graph.team.who
        VStack(spacing: 0) {
            Header(title: words.settings) {
                IconButton(art: Icons.bookOpen, label: pages.helpDesk_title, size: 44) { way.go(.help) }
                    .accessibilityIdentifier("help")
            }
            ScrollView {
                VStack(alignment: .leading, spacing: 10) {
                    Offline(graph: graph)
                    PillField(hint: pages.finding_label, text: $typed, leading: Icons.search)
                        .accessibilityIdentifier("searchSettings")
                    if typed.trimmingCharacters(in: .whitespaces).isEmpty {
                        group(pages.settingsSections_personal, sections(of: who, SettingsSection.personal))
                        group(
                            pages.settingsSections_ofServer(graph.serverName),
                            sections(of: who, SettingsSection.ofServer))
                    } else {
                        results(who)
                    }
                }
                .padding(16)
            }
            .scrollDismissesKeyboard(.interactively)
        }
        .task(id: graph.team.link == .online) { await look() }
    }

    @ViewBuilder
    private func group(_ title: String, _ listed: [SettingsSection]) -> some View {
        if !listed.isEmpty {
            Heading(title)
            Card(spacing: 0) {
                ForEach(listed, id: \.self) { section in
                    let drawn = drawing(of: section)
                    SettingsRow(
                        title: pages.settingsSections_names[section.rawValue] ?? "", note: note(section),
                        alert: section == .servidor && newerServer ? pages.settingsSections_newVersion : ""
                    ) {
                        if section == .perfil {
                            Initial(name: graph.shownName(words.owner), size: 32)
                        } else {
                            Icon(art: drawn.art, ink: tone(drawn.tone), size: 32, lit: true)
                        }
                    } action: {
                        way.go(.section(section))
                    }
                    .accessibilityIdentifier("section-\(section.rawValue)")
                }
            }
        }
    }

    @ViewBuilder
    private func results(_ who: Who) -> some View {
        let found = findCards(typed, who) { "\(title(of: $0, pages)) \(pages.finding_words[$0.rawValue] ?? "")" }
        if found.isEmpty {
            Text(pages.finding_none).letters().foregroundStyle(Tint.muted)
        } else {
            Card(spacing: 0) {
                ForEach(found, id: \.self) { card in
                    if let section = card.section(who) {
                        let drawn = drawing(of: card)
                        SettingsRow(
                            title: title(of: card, pages),
                            note: pages.settingsSections_names[section.rawValue] ?? ""
                        ) {
                            Icon(art: drawn.art, ink: tone(drawn.tone), size: 32, lit: true)
                        } action: {
                            way.go(.section(section))
                        }
                    }
                }
            }
        }
    }

    private var newerServer: Bool { graph.team.owns && graph.updating.offer?.newer != nil }

    private func look() async {
        guard graph.team.link == .online, let session = graph.session else { return }
        let who = graph.team.who
        server = await session.told(.settings(), "settings").0 ?? server
        if who.assistant && who.participates {
            offering = await session.told(.offering(), "offering").0 ?? offering
        }
        if who.participates {
            let written: [Rule]? = await session.told(.rules(), "rules").0
            rules = written?.count ?? rules
            let going: StandingLeaves? = await session.told(.standing(), "standing").0
            leaves = going?.leaves.count ?? leaves
        }
        if who.manages { graph.tell { $0.read(Questions.people) } }
        if graph.team.owns {
            await graph.updating.look(session)
            let found: Checkup? = await session.told(.checkup(), "care").0
            fine = found.map(\.problems.isEmpty) ?? fine
        }
    }

    private func note(_ section: SettingsSection) -> String {
        let about = pages.settingsSections_notes[section.rawValue] ?? ""
        switch section {
        case .avisos: return noticesNote
        case .sugestoes:
            guard let offering, offering.on else { return about }
            return "\(reachSaid(offering.reach, pages)). \(pages.offering_howMany(offering.times))"
        case .permissoes:
            guard let rules, let leaves else { return about }
            return pages.settingsSections_permissionsCount(rules, leaves)
        case .dispositivos:
            return server.map { pages.access_count($0.sessions.count) }
                ?? pages.settingsSections_about[section.rawValue] ?? ""
        case .provedores: return providersNote
        case .pessoas:
            guard graph.team.who.manages else { return pages.divides_title }
            let people = graph.team.answer(Questions.people)?.people.count
            return people.map { pages.settingsSections_peopleCount($0) } ?? pages.people_note
        case .servidor:
            return [graph.serverName, fine ? pages.settingsSections_fine : backupNote]
                .filter { !$0.isEmpty }.joined(separator: ". ")
        default: return about
        }
    }

    /// Where the notices reach the person now.
    private var noticesNote: String {
        let tied = chatWays.filter { server?.notices?.chat(of: $0)?.tied == true }.map(channelName)
        let places = (graph.choices.notices ? [pages.notices_thisPhone] : []) + tied
        return places.isEmpty ? pages.notices_off : words.listed(places)
    }

    private var providersNote: String {
        guard let server else { return pages.settingsSections_about["provedores"] ?? "" }
        let connected = server.engines.filter { $0.account != nil }.compactMap { engineNames[$0.engine] }
        if connected.isEmpty { return pages.models_noneConnected }
        let names = words.listed(connected)
        if !graph.team.owns { return pages.models_areConnected(names, connected.count) }
        let language = graph.choices.language
        let spend = graph.team.workspace?.spend
        var used = pages.amount(spend?.usedUsd ?? 0, estimated: spend?.estimated == true, locale: language)
        if let limit = server.limitUsd { used += " \(pages.outOf(dollars(limit, locale: language)))" }
        return pages.settingsSections_providersInUse(names, used)
    }

    private var backupNote: String {
        guard graph.team.owns, let backup = server?.backup else { return "" }
        guard let at = backup.at else { return pages.backup_none }
        let when = Date(timeIntervalSince1970: Double(at) / 1000)
            .formatted(.dateTime.day().month().hour().minute().locale(Locale(identifier: graph.choices.language)))
        return "\(pages.settingsPage_groups["backup"] ?? ""): \(when)"
    }
}

func dollars(_ value: Double, locale: String) -> String {
    value.formatted(.currency(code: "USD").locale(Locale(identifier: locale)))
}

func reachSaid(_ reach: String, _ pages: any PageWords) -> String {
    reach == "calm" ? pages.offering_calm : reach == "active" ? pages.offering_active : pages.offering_normal
}

/// The name of a card, as its row and the search say it.
func title(of card: SettingsCard, _ pages: any PageWords) -> String {
    switch card {
    case .voce: pages.youCard_title
    case .ausente: pages.outOfOffice_title
    case .modo: pages.mode_title
    case .regras: pages.rules_title
    case .feitos: pages.deeds_title
    default: pages.settingsPage_groups[card.rawValue] ?? ""
    }
}

/// The drawing and the colour of each section, as web/src/settings/groups.ts.
private func drawing(of section: SettingsSection) -> (art: Art, tone: String) {
    switch section {
    case .perfil: (Icons.user, "blue")
    case .aparencia: (Icons.palette, "violet")
    case .avisos: (Icons.bell, "orange")
    case .sugestoes: (Icons.hand, "violet")
    case .permissoes: (Icons.shield, "green")
    case .dados: (Icons.key, "orange")
    case .dispositivos: (Icons.smartphone, "green")
    case .provedores: (Icons.cpu, "blue")
    case .bots: (Icons.users, "violet")
    case .pessoas: (Icons.users, "pink")
    case .servidor: (Icons.server, "orange")
    }
}

/// And of each card.
func drawing(of card: SettingsCard) -> (art: Art, tone: String) {
    switch card {
    case .voce, .ausente: (Icons.user, "blue")
    case .conta: (Icons.trash, "pink")
    case .tema, .modo: (Icons.palette, "violet")
    case .fundo: (Icons.image, "blue")
    case .idioma: (Icons.languages, "green")
    case .voz: (Icons.mic, "blue")
    case .avisos: (Icons.bell, "orange")
    case .onde: (Icons.send, "blue")
    case .excecoes: (Icons.users, "violet")
    case .silencio: (Icons.calendarClock, "violet")
    case .som: (Icons.bell, "blue")
    case .sistema: (Icons.send, "violet")
    case .oferecer: (Icons.hand, "violet")
    case .temas: (Icons.sparkle, "violet")
    case .regras, .feitos, .confianca, .registro: (Icons.shield, "green")
    case .dados: (Icons.contact, "green")
    case .senhas: (Icons.key, "orange")
    case .navegador, .logins: (Icons.globe, "blue")
    case .notas: (Icons.archive, "violet")
    case .cofre: (Icons.lock, "orange")
    case .acesso: (Icons.shield, "orange")
    case .instalar: (Icons.smartphone, "green")
    case .ligacao: (Icons.wifi, "green")
    case .modelos: (Icons.cpu, "blue")
    case .limite: (Icons.wallet, "blue")
    case .aperto: (Icons.lifeBuoy, "green")
    case .servicos: (Icons.server, "violet")
    case .ferramentas: (Icons.blocks, "violet")
    case .conectores, .outrosApps: (Icons.plug, "violet")
    case .padrao: (Icons.users, "violet")
    case .ritmo: (Icons.zap, "blue")
    case .rodando: (Icons.play, "pink")
    case .pessoas: (Icons.users, "violet")
    case .nome, .servidores: (Icons.server, "orange")
    case .programa: (Icons.refresh, "green")
    case .tudo, .fora: (Icons.server, "green")
    case .certo: (Icons.wrench, "orange")
    case .sozinho: (Icons.wrench, "violet")
    case .backup: (Icons.archive, "green")
    case .antigas: (Icons.archive, "orange")
    case .espaco: (Icons.server, "blue")
    case .horario: (Icons.clock, "orange")
    case .lugar: (Icons.globe, "blue")
    case .denuncias: (Icons.triangleAlert, "orange")
    case .terminal: (Icons.squareTerminal, "violet")
    }
}

/// A line that leads somewhere: a drawing where it has one, a name, what stands under it and an arrow.
struct SettingsRow<Lead: View>: View {
    let title: String
    var note = ""
    /// What waits there, said by an orange dot.
    var alert = ""
    @ViewBuilder let lead: Lead
    let action: () -> Void

    var body: some View {
        Button(action: action) {
            HStack(spacing: 12) {
                if Lead.self != EmptyView.self { lead.frame(width: 32).accessibilityHidden(true) }
                VStack(alignment: .leading, spacing: 2) {
                    Text(title).letters(Letters.s15, .semibold)
                    if !note.isEmpty { Text(note).letters(Letters.s13).foregroundStyle(Tint.muted) }
                }
                .frame(maxWidth: .infinity, alignment: .leading)
                .multilineTextAlignment(.leading)
                if !alert.isEmpty {
                    Circle().fill(Tint.orange).frame(width: 10, height: 10)
                        .accessibilityElement()
                        .accessibilityLabel(alert)
                }
                Icon(art: Icons.chevronRight, ink: Tint.muted, size: 16)
            }
            .padding(.vertical, 8)
            .frame(minHeight: 56)
            .contentShape(Rectangle())
        }
        .buttonStyle(.plain)
    }
}

extension SettingsRow where Lead == EmptyView {
    init(title: String, note: String = "", action: @escaping () -> Void) {
        self.init(title: title, note: note, lead: { EmptyView() }, action: action)
    }
}

/// The circle with the first letter of a person.
struct Initial: View {
    let name: String
    let size: Double

    var body: some View {
        Text(String(name.prefix(1)).uppercased())
            // The letter stays inside its circle, whatever the size of the letters of the system.
            .font(.system(size: size * 0.45, weight: .semibold))
            .foregroundStyle(.white)
            .frame(width: size, height: size)
            .background(Tint.pink, in: Circle())
            .accessibilityHidden(true)
    }
}
