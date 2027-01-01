import type { App } from '../lib/app.svelte'
import { t } from '../lib/page-texts'
import type { Connector, Often } from '../lib/protocol'
import type { SettingsGroup, SettingsSection } from '../lib/route'
import type { IconSource } from '../ui/icons'
import { more } from '../ui/moreIcons'
import { sought } from './finding.svelte'

/** Every card of the settings. The ones that are not a group show on a phone inside another screen. */
export type CardName = SettingsGroup | 'sistema' | 'notas' | 'servidores' | 'aperto' | 'antigas' | 'fora' | 'excecoes' | 'silencio' | 'som' | 'temas' | 'tema' | 'fundo' | 'idioma' | 'onde' | 'instalar' | 'voz' | 'navegador' | 'logins' | 'extensao' | 'oferecer' | 'denuncias' | 'conta' | 'registro' | 'nome' | 'terminal' | CareCard | GeneralCard

/** The cards about keeping the server well. */
type CareCard = 'tudo' | 'sozinho' | 'espaco' | 'outrosApps' | 'certo' | 'ligacao'

/** The cards of the general settings. */
type GeneralCard = 'programa' | 'rodando' | 'ritmo' | 'horario' | 'padrao'

export type Look = { icon: IconSource; tone: 'blue' | 'violet' | 'green' | 'orange' | 'pink' }

/**
 * Whether this person has the card of a group: some are only of the owner, and some not of who only
 * watches. The people are also of who only divides things with them.
 */
export const hasGroup = ({ owns, participates }: App, name: SettingsGroup): boolean =>
  (owns || SHARED_GROUPS.includes(name) || (name === 'pessoas' && participates)) && (participates || !ANSWERING_GROUPS.includes(name))

export const sectionLooks: Record<SettingsSection, Look> = {
  perfil: { icon: more.user, tone: 'blue' },
  aparencia: { icon: more.palette, tone: 'violet' },
  avisos: { icon: 'bell', tone: 'orange' },
  sugestoes: { icon: 'hand', tone: 'violet' },
  permissoes: { icon: 'shield', tone: 'green' },
  dados: { icon: more.key, tone: 'orange' },
  dispositivos: { icon: more.smartphone, tone: 'green' },
  provedores: { icon: more.cpu, tone: 'blue' },
  bots: { icon: 'users', tone: 'violet' },
  pessoas: { icon: 'users', tone: 'pink' },
  servidor: { icon: more.server, tone: 'orange' },
}

/** How many a day each choice of the offering lets through, as the server counts them. */
export const TIMES: Record<Often, number> = { calm: 1, normal: 3, active: 6 }

/** Only of who has everything shown: the simple screens neither name nor offer them. */
export const ADVANCED_GROUPS: SettingsGroup[] = ['servicos', 'ferramentas', 'conectores', 'cofre']

/** Whether the card of a group is on its section: an advanced one also for who asked for it by its address. */
export const showsGroup = (app: App, name: SettingsGroup, wanted?: SettingsGroup): boolean =>
  hasGroup(app, name) && (app.advanced || !ADVANCED_GROUPS.includes(name) || wanted === name)

/** What a person keeps for the bots to fill in: nothing for who only watches. */
export const KEPT_GROUPS: SettingsGroup[] = ['senhas', 'dados']

/** The ones with something for who is not the owner. */
const SHARED_GROUPS: SettingsGroup[] = ['avisos', 'acesso', 'confianca', ...KEPT_GROUPS]

/** For who says yes and no, and so not for who only watches. */
const ANSWERING_GROUPS: SettingsGroup[] = ['confianca', ...KEPT_GROUPS]

export const groupLooks: Record<CardName, Look> = {
  modelos: { icon: more.cpu, tone: 'blue' },
  servicos: { icon: more.server, tone: 'violet' },
  ferramentas: { icon: more.blocks, tone: 'violet' },
  limite: { icon: 'wallet', tone: 'blue' },
  avisos: { icon: 'bell', tone: 'orange' },
  oferecer: { icon: 'hand', tone: 'violet' },
  denuncias: { icon: more.triangleAlert, tone: 'orange' },
  conta: { icon: 'trash', tone: 'pink' },
  registro: { icon: 'shield', tone: 'green' },
  nome: { icon: more.server, tone: 'orange' },
  onde: { icon: 'send', tone: 'blue' },
  excecoes: { icon: 'users', tone: 'violet' },
  silencio: { icon: 'calendarClock', tone: 'violet' },
  som: { icon: 'bell', tone: 'blue' },
  temas: { icon: 'sparkle', tone: 'violet' },
  sistema: { icon: 'send', tone: 'violet' },
  notas: { icon: more.archive, tone: 'violet' },
  instalar: { icon: more.smartphone, tone: 'green' },
  conectores: { icon: 'plug', tone: 'violet' },
  cofre: { icon: more.lock, tone: 'orange' },
  senhas: { icon: more.key, tone: 'orange' },
  dados: { icon: more.contact, tone: 'green' },
  backup: { icon: more.archive, tone: 'green' },
  pessoas: { icon: 'users', tone: 'violet' },
  acesso: { icon: 'shield', tone: 'orange' },
  confianca: { icon: 'shield', tone: 'green' },
  lugar: { icon: 'globe', tone: 'blue' },
  servidores: { icon: more.server, tone: 'orange' },
  aperto: { icon: more.lifeBuoy, tone: 'green' },
  antigas: { icon: more.archive, tone: 'orange' },
  fora: { icon: more.server, tone: 'green' },
  tema: { icon: more.sunMoon, tone: 'violet' },
  fundo: { icon: 'image', tone: 'blue' },
  idioma: { icon: more.languages, tone: 'green' },
  voz: { icon: 'mic', tone: 'blue' },
  navegador: { icon: 'globe', tone: 'blue' },
  logins: { icon: 'globe', tone: 'blue' },
  extensao: { icon: more.mousePointer, tone: 'blue' },
  tudo: { icon: more.server, tone: 'green' },
  sozinho: { icon: more.wrench, tone: 'violet' },
  espaco: { icon: more.server, tone: 'blue' },
  outrosApps: { icon: 'plug', tone: 'violet' },
  certo: { icon: more.wrench, tone: 'orange' },
  ligacao: { icon: 'wifi', tone: 'green' },
  terminal: { icon: 'squareTerminal', tone: 'violet' },
  programa: { icon: more.refresh, tone: 'green' },
  rodando: { icon: 'play', tone: 'pink' },
  ritmo: { icon: 'zap', tone: 'blue' },
  horario: { icon: 'clock', tone: 'orange' },
  padrao: { icon: 'users', tone: 'violet' },
}

/** Brings the card the address asks for into view. The search marks the one it was after by itself. */
export const shows = (wanted: boolean) => (card: HTMLElement) => {
  if (!wanted || sought.name) return
  card.scrollIntoView({ block: 'nearest' })
  card.focus({ preventScroll: true })
}

/** How many connectors wait for something, and what their line says of them. */
export function connectorsStand(connectors: Connector[]): { broken: number; note: string } {
  const broken = connectors.filter((one) => one.error).length
  return { broken, note: broken > 0 ? t.connectors.needAttention(broken) : t.connectors.count(connectors.length) }
}
