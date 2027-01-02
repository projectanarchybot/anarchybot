/** What the search of the settings knows: every card, who has it and where it is. */
import type { App } from '../lib/app.svelte'
import { plain } from '../lib/mention'
import { t } from '../lib/page-texts'
import { SETTINGS, settingsHref, type SettingsGroup, type SettingsSection } from '../lib/route'
import type { Findable } from './finding.svelte'
import { ADVANCED_GROUPS, hasGroup } from './groups'
import { extensionStore } from './extensionStore'

type Card = {
  /** The section it is in. Without one it is on the way in of the settings itself. */
  section?: SettingsSection | ((app: App) => SettingsSection)
  has?: (app: App) => boolean
}

const group = (name: SettingsGroup, section: Card['section']): Card => ({
  section,
  has: (app) => hasGroup(app, name) && (app.advanced || !ADVANCED_GROUPS.includes(name)),
})
const owner = (section: Card['section']): Card => ({ section, has: (app) => app.owns })

/** What is the server's for who owns it, and the person's own for who does not. */
const ownersOr =
  (section: SettingsSection) =>
  ({ owns }: App): SettingsSection =>
    owns ? 'servidor' : section

const browsing = (app: App) => app.workspace?.browser !== undefined && hasGroup(app, 'senhas')

export const CARDS: Record<Findable, Card> = {
  voce: { section: 'perfil' },
  ausente: { section: 'perfil', has: (app) => app.participates },
  conta: { section: 'perfil', has: (app) => !app.owns },
  tema: { section: 'aparencia' },
  fundo: { section: 'aparencia' },
  idioma: { section: 'aparencia' },
  voz: { section: 'aparencia', has: (app) => app.voice !== undefined },
  jeito: { section: 'dispositivos' },
  modo: { section: 'aparencia' },
  avisos: { section: 'avisos', has: (app) => app.owns },
  onde: { section: 'avisos' },
  excecoes: { section: 'avisos' },
  silencio: { section: 'avisos' },
  som: { section: 'avisos' },
  sistema: { section: 'avisos', has: (app) => app.participates },
  oferecer: { section: 'sugestoes', has: (app) => app.participates && app.assistantId !== undefined },
  temas: { section: 'sugestoes', has: (app) => app.participates && app.assistantId !== undefined },
  regras: { section: 'permissoes' },
  confianca: group('confianca', 'permissoes'),
  feitos: { section: 'permissoes' },
  dados: group('dados', 'dados'),
  senhas: group('senhas', 'dados'),
  navegador: { section: 'dados', has: browsing },
  logins: { section: 'dados', has: browsing },
  notas: { section: 'dados', has: (app) => app.owns },
  cofre: group('cofre', 'dados'),
  acesso: group('acesso', 'dispositivos'),
  registro: { section: 'dispositivos' },
  extensao: { section: 'dispositivos', has: (app) => extensionStore(app) !== undefined },
  instalar: { section: 'dispositivos' },
  ligacao: { section: 'dispositivos' },
  modelos: group('modelos', 'provedores'),
  limite: group('limite', 'provedores'),
  aperto: group('limite', 'provedores'),
  servicos: group('servicos', 'provedores'),
  ferramentas: group('ferramentas', 'provedores'),
  conectores: group('conectores', 'provedores'),
  padrao: { section: 'provedores', has: (app) => app.owns && app.advanced },
  ritmo: owner('bots'),
  rodando: owner('bots'),
  pessoas: { section: 'pessoas', has: (app) => app.participates },
  nome: { section: 'servidor', has: (app) => app.manages },
  programa: owner('servidor'),
  tudo: owner('servidor'),
  certo: owner('servidor'),
  sozinho: owner('servidor'),
  backup: group('backup', ownersOr('dados')),
  antigas: { section: ownersOr('dados'), has: (app) => app.owns || app.participates },
  fora: owner('servidor'),
  espaco: owner('servidor'),
  horario: owner('servidor'),
  lugar: owner(ownersOr('dispositivos')),
  servidores: { section: ownersOr('dispositivos') },
  outrosApps: owner('servidor'),
  denuncias: { section: 'servidor', has: (app) => app.manages },
  terminal: { section: 'servidor', has: (app) => app.owns && app.advanced },
  ajuda: {},
}

/** The sections, in the order they are listed: the person's own, then the server's. */
export const PERSONAL: readonly SettingsSection[] = ['perfil', 'aparencia', 'avisos', 'sugestoes', 'permissoes', 'dados', 'dispositivos']
export const OF_SERVER: readonly SettingsSection[] = ['provedores', 'bots', 'pessoas', 'servidor']

export function sectionOf(name: Findable, app: App): SettingsSection | undefined {
  const { section } = CARDS[name]
  return typeof section === 'function' ? section(app) : section
}

/** Whether this person has any card in the section. */
export const hasSection = (app: App, section: SettingsSection): boolean =>
  (Object.keys(CARDS) as Findable[]).some((name) => sectionOf(name, app) === section && (CARDS[name].has?.(app) ?? true))

/** The person's own sections and then the server's, each with those this person has a card in. */
export const sectionLists = (app: App): { own: SettingsSection[]; server: SettingsSection[] } => ({
  own: PERSONAL.filter((one) => hasSection(app, one)),
  server: OF_SERVER.filter((one) => hasSection(app, one)),
})

export function titleOf(name: Findable): string {
  const own = { voce: t.youCard.title, ausente: t.outOfOffice.title, modo: t.mode.title, regras: t.rules.title, feitos: t.deeds.title, ajuda: t.helpDesk.title, jeito: t.way.title }
  return name in own ? own[name as keyof typeof own] : t.settingsPage.groups[name as keyof typeof t.settingsPage.groups]
}

/**
 * The sentence a card already has about what is in it, under its name in a result. The words it is
 * found by are never shown: they are for finding it, not for reading.
 */
export function noteOf(name: Findable, app: App): string | undefined {
  const notes: Partial<Record<Findable, string>> = {
    modo: t.mode.help,
    cofre: t.vault.note,
    senhas: t.sites.listNote,
    dados: t.sites.dataNote,
    pessoas: app.manages ? t.people.note : t.divides.title,
    lugar: t.places.note,
    regras: t.rules.help,
    ajuda: t.helpDesk.note,
    jeito: t.way.opensHelp,
    confianca: t.standing.note,
    notas: t.ties.notes.help,
    sistema: t.ties.tell.help,
  }
  return notes[name]
}

/** The cards that have every word typed, in their name or in what people call what is in them: by the name first. */
export function findCards(app: App, typed: string): Findable[] {
  const words = plain(typed).split(/\s+/).filter(Boolean)
  if (words.length === 0) return []
  const has = (said: string) => words.every((word) => plain(said).includes(word))
  return (Object.keys(CARDS) as Findable[])
    .filter((name) => (CARDS[name].has?.(app) ?? true) && has(`${titleOf(name)} ${t.finding.words[name]}`))
    .sort((a, b) => Number(has(titleOf(b))) - Number(has(titleOf(a))))
}

/** Where a card is: in its section. */
export function addressOf(name: Findable, app: App): string {
  // A page of its own, in the store, and a row leads to it.
  if (name === 'conectores') return settingsHref(name)
  const section = sectionOf(name, app)
  return section ? settingsHref(section) : SETTINGS
}
