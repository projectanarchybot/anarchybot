// Every card of the settings, who has it and the section it is in: web/src/settings/findable.ts for the
// telephone, so that a section, a search and a notice agree on where a thing is.
import Foundation

/// Who looks, as far as the settings care.
public struct Who: Sendable, Equatable {
    public var owns: Bool
    /// Who owns, or helps to run the server.
    public var manages: Bool
    /// Everybody but who only looks.
    public var participates: Bool
    public var advanced: Bool
    /// The server can hear and speak.
    public var voice: Bool
    /// There is a bot of the person to offer help.
    public var assistant: Bool
    /// The machine of the server has a browser to give to bots.
    public var browser: Bool

    public init(
        owns: Bool, manages: Bool, participates: Bool, advanced: Bool = false, voice: Bool = false,
        assistant: Bool = true, browser: Bool = false
    ) {
        self.owns = owns
        self.manages = manages
        self.participates = participates
        self.advanced = advanced
        self.voice = voice
        self.assistant = assistant
        self.browser = browser
    }
}

/// The sections, in the order they are listed: the person's own, then the server's.
public enum SettingsSection: String, Sendable, Hashable, CaseIterable {
    case perfil, aparencia, avisos, sugestoes, permissoes, dados, dispositivos
    case provedores, bots, pessoas, servidor

    public static let personal: [SettingsSection] = [
        .perfil, .aparencia, .avisos, .sugestoes, .permissoes, .dados, .dispositivos,
    ]
    public static let ofServer: [SettingsSection] = [.provedores, .bots, .pessoas, .servidor]
}

/// The sections of `listed` this person has a card in.
public func sections(of who: Who, _ listed: [SettingsSection]) -> [SettingsSection] {
    listed.filter { section in SettingsCard.allCases.contains { $0.section(who) == section && $0.shows(who) } }
}

/// The cards by their names on the web, in the order the search lists them.
public enum SettingsCard: String, Sendable, Hashable, CaseIterable {
    case voce, ausente, conta, tema, fundo, idioma, voz, modo
    case avisos, onde, excecoes, silencio, som, sistema, oferecer, temas
    case regras, confianca, feitos, dados, senhas, navegador, logins, notas, cofre, acesso, registro, ligacao
    case modelos, limite, aperto, servicos, ferramentas, conectores, padrao, ritmo, rodando, pessoas
    case nome, programa, tudo, certo, sozinho, backup, antigas, fora, espaco, horario, lugar, servidores
    case outrosApps, denuncias, terminal

    /// The app draws it itself. The others are a line that opens the web at it.
    public var native: Bool {
        switch self {
        case .voce, .ausente, .conta, .tema, .fundo, .idioma, .voz, .modo, .avisos, .onde, .excecoes, .silencio,
            .som, .sistema, .oferecer, .temas, .regras, .confianca, .feitos, .pessoas, .acesso, .modelos, .limite,
            .nome, .programa, .tudo, .certo, .sozinho, .backup, .antigas, .espaco, .horario, .dados, .senhas, .notas,
            .cofre, .registro, .aperto, .ritmo, .rodando,
            .lugar, .servidores, .fora, .denuncias:
            true
        default: false
        }
    }

    public func section(_ who: Who) -> SettingsSection? {
        switch self {
        case .voce, .ausente, .conta: .perfil
        case .tema, .fundo, .idioma, .voz, .modo: .aparencia
        case .avisos, .onde, .excecoes, .silencio, .som, .sistema: .avisos
        case .oferecer, .temas: .sugestoes
        case .regras, .confianca, .feitos: .permissoes
        case .dados, .senhas, .navegador, .logins, .notas, .cofre: .dados
        case .acesso, .registro, .ligacao: .dispositivos
        case .modelos, .limite, .aperto, .servicos, .ferramentas, .conectores, .padrao: .provedores
        case .ritmo, .rodando: .bots
        case .pessoas: .pessoas
        case .nome, .programa, .tudo, .certo, .sozinho, .fora, .espaco, .horario, .outrosApps, .denuncias, .terminal:
            .servidor
        // What is the server's for who owns it, and the person's own for who does not.
        case .backup, .antigas: who.owns ? .servidor : .dados
        case .lugar, .servidores: who.owns ? .servidor : .dispositivos
        }
    }

    public func shows(_ who: Who) -> Bool {
        switch self {
        case .voce, .tema, .fundo, .idioma, .modo, .onde, .excecoes, .silencio, .som, .regras, .feitos,
            .registro, .ligacao, .servidores:
            true
        case .ausente, .sistema, .pessoas: who.participates
        case .conta: !who.owns
        case .voz: who.voice
        case .avisos, .notas, .ritmo, .rodando, .programa, .tudo, .certo, .sozinho, .fora, .espaco, .horario, .lugar,
            .outrosApps:
            who.owns
        case .oferecer, .temas: who.participates && who.assistant
        case .confianca, .dados, .senhas: who.participates
        case .navegador, .logins: who.browser && who.participates
        case .acesso: true
        case .modelos, .limite, .aperto, .backup: who.owns
        case .cofre, .servicos, .ferramentas, .conectores: who.owns && who.advanced
        case .padrao, .terminal: who.owns && who.advanced
        case .nome, .denuncias: who.manages
        case .antigas: who.owns || who.participates
        }
    }

    /// The ones the web has an address for; the others are reached by their section.
    private var addressed: Bool {
        switch self {
        case .modelos, .servicos, .ferramentas, .limite, .avisos, .conectores, .cofre, .senhas, .dados, .backup,
            .pessoas, .acesso, .confianca, .lugar, .tudo, .programa, .certo, .sozinho, .espaco, .horario, .fora,
            .antigas, .denuncias, .outrosApps, .servidores, .terminal:
            true
        default: false
        }
    }

    /// Where the web shows it.
    public func address(_ who: Who) -> String {
        webSettings(addressed ? rawValue : section(who)?.rawValue)
    }
}

/// The address of the settings on the web, or of a part of them.
public func webSettings(_ part: String? = nil) -> String {
    part.map { "#/configuracoes/\($0)" } ?? "#/configuracoes"
}

public enum SettingsPlace: Sendable, Equatable {
    case entry
    case section(SettingsSection)
}

/// Where an address of the web leads in the settings of this person; nothing when it is not of them. What they
/// may not see opens the way in.
public func settingsPlace(_ address: String, _ who: Who) -> SettingsPlace? {
    let parts = address.split(separator: "/").map(String.init)
    let asked: String
    // The consumption of the month is said with the providers.
    if parts == ["#", "uso"] {
        asked = SettingsSection.provedores.rawValue
    } else if parts.count >= 2, parts[0] == "#", parts[1] == "configuracoes" {
        guard parts.count > 2 else { return .entry }
        asked = parts[2]
    } else {
        return nil
    }
    if let section = SettingsSection(rawValue: asked), !sections(of: who, [section]).isEmpty {
        return .section(section)
    }
    if let card = SettingsCard(rawValue: asked), card.shows(who), let section = card.section(who) {
        return .section(section)
    }
    return .entry
}

/// The cards that have every word typed in what `said` gives of each: its name and what people call what is in it.
public func findCards(_ typed: String, _ who: Who, said: (SettingsCard) -> String) -> [SettingsCard] {
    let words = plain(typed).split(whereSeparator: \.isWhitespace)
    guard !words.isEmpty else { return [] }
    return SettingsCard.allCases.filter { card in
        guard card.shows(who) else { return false }
        let all = plain(said(card))
        return words.allSatisfy { all.contains($0) }
    }
}
