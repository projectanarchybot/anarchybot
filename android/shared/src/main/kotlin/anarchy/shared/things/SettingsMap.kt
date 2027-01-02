// Where each thing of the settings is and who has it (web/src/settings/findable.ts): the way in, the
// search, the addresses the notices of the server lead to and the rows that open the web read it here.
package anarchy.shared.things

import anarchy.shared.state.TeamState

/** The sections, in the order they are listed: the person's own, then the server's. */
enum class SettingsSection(
    val key: String,
    val server: Boolean = false,
) {
    PERFIL("perfil"),
    APARENCIA("aparencia"),
    AVISOS("avisos"),
    SUGESTOES("sugestoes"),
    PERMISSOES("permissoes"),
    DADOS("dados"),
    DISPOSITIVOS("dispositivos"),
    PROVEDORES("provedores", server = true),
    BOTS("bots", server = true),
    PESSOAS("pessoas", server = true),
    SERVIDOR("servidor", server = true),
}

/** What of the person who looks decides what they have. */
data class SettingsReader(
    val owns: Boolean,
    val participates: Boolean,
    val manages: Boolean,
    val advanced: Boolean,
    val voice: Boolean,
    val assistant: Boolean,
    val browser: Boolean,
)

fun TeamState.settingsReader() =
    SettingsReader(owns, participates, manages, advanced, workspace?.voice != null, assistantId != null, workspace?.browser == true)

/** The groups that are also of who is not the owner, and those of who says yes and no. */
private val SHARED = setOf("avisos", "acesso", "confianca", "senhas", "dados")
private val ANSWERING = setOf("confianca", "senhas", "dados")

/** Only of who has everything shown. */
private val ADVANCED = setOf("servicos", "ferramentas", "conectores", "cofre")

/** The names the web has an address for; the others are opened by their section. */
private val ADDRESSED =
    setOf(
        "modelos",
        "servicos",
        "ferramentas",
        "limite",
        "avisos",
        "conectores",
        "cofre",
        "senhas",
        "dados",
        "backup",
        "pessoas",
        "acesso",
        "confianca",
        "lugar",
        "tudo",
        "programa",
        "certo",
        "sozinho",
        "espaco",
        "horario",
        "fora",
        "antigas",
        "denuncias",
        "outrosApps",
        "servidores",
        "terminal",
    )

private fun SettingsReader.group(name: String) =
    (owns || name in SHARED) && (participates || name !in ANSWERING) && (advanced || name !in ADVANCED)

private fun SettingsReader.offered() = participates && assistant

private val owners: SettingsReader.() -> Boolean = { owns }
private val everybody: SettingsReader.() -> Boolean = { true }

private fun fixed(section: SettingsSection): SettingsReader.() -> SettingsSection = { section }

/** What is the server's for who owns it, and the person's own for who does not. */
private fun ownersOr(section: SettingsSection): SettingsReader.() -> SettingsSection = { if (owns) SettingsSection.SERVIDOR else section }

/** One card of the web, by its name there. `web`: the phone has no screen of it, and a row opens the web. */
enum class SettingsCard(
    val key: String,
    val section: SettingsReader.() -> SettingsSection,
    val has: SettingsReader.() -> Boolean = everybody,
    val web: Boolean = false,
) {
    VOCE("voce", fixed(SettingsSection.PERFIL)),
    AUSENTE("ausente", fixed(SettingsSection.PERFIL), { participates }, web = true),
    CONTA("conta", fixed(SettingsSection.PERFIL), { !owns }),
    TEMA("tema", fixed(SettingsSection.APARENCIA)),
    FUNDO("fundo", fixed(SettingsSection.APARENCIA)),
    IDIOMA("idioma", fixed(SettingsSection.APARENCIA)),
    VOZ("voz", fixed(SettingsSection.APARENCIA), { voice }),
    JEITO("jeito", fixed(SettingsSection.DISPOSITIVOS), web = true),
    MODO("modo", fixed(SettingsSection.APARENCIA)),
    AVISOS("avisos", fixed(SettingsSection.AVISOS), owners),
    ONDE("onde", fixed(SettingsSection.AVISOS)),
    EXCECOES("excecoes", fixed(SettingsSection.AVISOS)),
    SILENCIO("silencio", fixed(SettingsSection.AVISOS)),
    SOM("som", fixed(SettingsSection.AVISOS)),
    SISTEMA("sistema", fixed(SettingsSection.AVISOS), { participates }, web = true),
    OFERECER("oferecer", fixed(SettingsSection.SUGESTOES), { offered() }),
    TEMAS("temas", fixed(SettingsSection.SUGESTOES), { offered() }),
    REGRAS("regras", fixed(SettingsSection.PERMISSOES), web = true),
    CONFIANCA("confianca", fixed(SettingsSection.PERMISSOES), { group("confianca") }, web = true),
    FEITOS("feitos", fixed(SettingsSection.PERMISSOES), web = true),
    DADOS("dados", fixed(SettingsSection.DADOS), { group("dados") }, web = true),
    SENHAS("senhas", fixed(SettingsSection.DADOS), { group("senhas") }, web = true),
    NAVEGADOR("navegador", fixed(SettingsSection.DADOS), { browser && group("senhas") }, web = true),
    LOGINS("logins", fixed(SettingsSection.DADOS), { browser && group("senhas") }, web = true),
    NOTAS("notas", fixed(SettingsSection.DADOS), owners, web = true),
    COFRE("cofre", fixed(SettingsSection.DADOS), { group("cofre") }, web = true),
    ACESSO("acesso", fixed(SettingsSection.DISPOSITIVOS), { group("acesso") }),
    REGISTRO("registro", fixed(SettingsSection.DISPOSITIVOS), web = true),
    MODELOS("modelos", fixed(SettingsSection.PROVEDORES), { group("modelos") }),
    LIMITE("limite", fixed(SettingsSection.PROVEDORES), { group("limite") }),
    APERTO("aperto", fixed(SettingsSection.PROVEDORES), { group("limite") }, web = true),
    SERVICOS("servicos", fixed(SettingsSection.PROVEDORES), { group("servicos") }, web = true),
    FERRAMENTAS("ferramentas", fixed(SettingsSection.PROVEDORES), { group("ferramentas") }, web = true),
    CONECTORES("conectores", fixed(SettingsSection.PROVEDORES), { group("conectores") }, web = true),
    PADRAO("padrao", fixed(SettingsSection.PROVEDORES), { owns && advanced }, web = true),
    RITMO("ritmo", fixed(SettingsSection.BOTS), owners, web = true),
    RODANDO("rodando", fixed(SettingsSection.BOTS), owners, web = true),
    PESSOAS("pessoas", fixed(SettingsSection.PESSOAS), { participates }),
    NOME("nome", fixed(SettingsSection.SERVIDOR), { manages }, web = true),
    PROGRAMA("programa", fixed(SettingsSection.SERVIDOR), owners),
    TUDO("tudo", fixed(SettingsSection.SERVIDOR), owners),
    CERTO("certo", fixed(SettingsSection.SERVIDOR), owners),
    SOZINHO("sozinho", fixed(SettingsSection.SERVIDOR), owners, web = true),
    BACKUP("backup", ownersOr(SettingsSection.DADOS), { group("backup") }),
    ANTIGAS("antigas", ownersOr(SettingsSection.DADOS), { owns || participates }, web = true),
    FORA("fora", fixed(SettingsSection.SERVIDOR), owners, web = true),
    ESPACO("espaco", fixed(SettingsSection.SERVIDOR), owners),
    HORARIO("horario", fixed(SettingsSection.SERVIDOR), owners, web = true),
    LUGAR("lugar", ownersOr(SettingsSection.DISPOSITIVOS), owners, web = true),
    SERVIDORES("servidores", ownersOr(SettingsSection.DISPOSITIVOS), web = true),
    OUTROS_APPS("outrosApps", fixed(SettingsSection.SERVIDOR), owners, web = true),
    DENUNCIAS("denuncias", fixed(SettingsSection.SERVIDOR), { manages }),
    TERMINAL("terminal", fixed(SettingsSection.SERVIDOR), { owns && advanced }, web = true),
    ;

    /** What comes after `#/configuracoes/` to have the web at this card. */
    fun address(reader: SettingsReader) = if (key in ADDRESSED) key else section(reader).key
}

/** Whether this person has any card in the section. */
fun hasSection(
    reader: SettingsReader,
    section: SettingsSection,
) = SettingsCard.entries.any { it.section(reader) == section && it.has(reader) }

/** The rows of a section that open the web. */
fun webCards(
    reader: SettingsReader,
    section: SettingsSection,
) = SettingsCard.entries.filter { it.web && it.has(reader) && it.section(reader) == section }

/**
 * The section an address asks for, by its own name or by that of a card. Null leaves the person at
 * the way in: nothing is there by that name, or nothing of theirs.
 */
fun sectionAsked(
    name: String,
    reader: SettingsReader,
): SettingsSection? {
    val section = SettingsSection.entries.find { it.key == name }
    if (section != null) return section.takeIf { hasSection(reader, it) }
    val card = SettingsCard.entries.find { it.key == name } ?: return null
    return card.section(reader).takeIf { card.has(reader) }
}

/** The cards that have every word typed in what `said` tells of them. */
fun findSettings(
    reader: SettingsReader,
    typed: String,
    said: (SettingsCard) -> String,
): List<SettingsCard> {
    val words = plain(typed).split(' ').filter(String::isNotEmpty)
    if (words.isEmpty()) return emptyList()
    return SettingsCard.entries.filter { card ->
        card.has(reader) && plain(said(card)).let { held -> words.all { it in held } }
    }
}
