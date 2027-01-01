/** What the search of the settings knows: every card, who has it and where it is. */
import type { App } from '../lib/app.svelte'
import { plain } from '../lib/mention'
import { t } from '../lib/page-texts'
import { SETTINGS, settingsHref, type SettingsGroup } from '../lib/route'
import type { Findable } from './finding.svelte'
import { ADVANCED_GROUPS, hasGroup } from './groups'
import { extensionStore } from './extensionStore'

type Card = {
  /** The screen a phone shows it on, when it is not the list of the settings. */
  screen?: SettingsGroup
  has?: (app: App) => boolean
}

const group = (name: SettingsGroup, screen = name): Card => ({
  screen,
  has: (app) => hasGroup(app, name) && (app.advanced || !ADVANCED_GROUPS.includes(name)),
})
const owner = (screen?: SettingsGroup): Card => ({ screen, has: (app) => app.owns })

export const CARDS: Record<Findable, Card> = {
  voce: {},
  ausente: { has: (app) => app.participates },
  modo: {},
  modelos: group('modelos'),
  servicos: group('servicos'),
  ferramentas: group('ferramentas'),
  limite: group('limite'),
  aperto: group('limite'),
  avisos: { screen: 'avisos', has: (app) => app.owns },
  oferecer: { screen: 'avisos', has: (app) => app.participates && app.assistantId !== undefined },
  onde: { screen: 'avisos' },
  instalar: { screen: 'avisos' },
  conectores: group('conectores'),
  cofre: group('cofre'),
  senhas: group('senhas'),
  navegador: { screen: 'senhas', has: (app) => app.workspace?.browser !== undefined && hasGroup(app, 'senhas') },
  logins: { screen: 'senhas', has: (app) => app.workspace?.browser !== undefined && hasGroup(app, 'senhas') },
  dados: group('dados'),
  notas: { screen: 'dados', has: (app) => app.owns },
  sistema: { screen: 'avisos', has: (app) => app.participates },
  confianca: group('confianca'),
  backup: group('backup'),
  antigas: { screen: 'backup', has: (app) => app.owns || app.participates },
  fora: owner('backup'),
  espaco: owner('backup'),
  pessoas: { screen: 'pessoas', has: (app) => app.participates },
  acesso: group('acesso'),
  extensao: { screen: 'acesso', has: (app) => extensionStore(app) !== undefined },
  ligacao: { screen: 'acesso' },
  outrosApps: owner('acesso'),
  registro: { screen: 'acesso' },
  conta: { screen: 'acesso', has: (app) => !app.owns },
  lugar: owner('lugar'),
  servidores: { screen: 'lugar' },
  certo: owner(),
  tudo: owner(),
  sozinho: owner(),
  denuncias: { has: (app) => app.manages },
  tema: {},
  fundo: {},
  idioma: {},
  voz: { has: (app) => app.voice !== undefined },
  nome: { has: (app) => app.manages },
  programa: owner(),
  rodando: owner(),
  ritmo: owner(),
  horario: owner(),
  padrao: { has: (app) => app.owns && app.advanced },
  regras: {},
  feitos: {},
  ajuda: {},
  jeito: {},
}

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

/** The cards that have every word typed, in their name or in what people call what is in them. */
export function findCards(app: App, typed: string): Findable[] {
  const words = plain(typed).split(/\s+/).filter(Boolean)
  if (words.length === 0) return []
  return (Object.keys(CARDS) as Findable[]).filter((name) => {
    const said = plain(`${titleOf(name)} ${t.finding.words[name]}`)
    return (CARDS[name].has?.(app) ?? true) && words.every((word) => said.includes(word))
  })
}

/** Where a card is: beside the others on a wide screen, and on the screen of its group on a phone. */
export function addressOf(name: Findable, app: App, narrow: boolean): string {
  // These two are pages of their own, and a row leads to them.
  if (name === 'pessoas' || name === 'conectores') return settingsHref(name)
  let screen = CARDS[name].screen
  // Who does not own the server has the servers with the devices, and the old conversations in the list.
  if (!app.owns) screen = name === 'servidores' ? 'acesso' : name === 'antigas' ? undefined : screen
  return narrow && screen ? settingsHref(screen) : SETTINGS
}
