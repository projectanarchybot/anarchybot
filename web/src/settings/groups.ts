import type { SettingsGroup } from '../lib/route'
import type { IconSource } from '../ui/icons'
import { more } from '../ui/moreIcons'

/** Every card of the settings. The ones that are not a group show on a phone inside another screen. */
export type CardName = SettingsGroup | 'tema' | 'idioma' | 'onde' | 'instalar'

type Look = { icon: IconSource; tone: 'blue' | 'violet' | 'green' | 'orange' }

/** The ones with something for who is not the owner. */
export const SHARED_GROUPS: SettingsGroup[] = ['assistente', 'avisos', 'acesso']

export const groupLooks: Record<CardName, Look> = {
  assistente: { icon: more.smile, tone: 'violet' },
  modelos: { icon: more.cpu, tone: 'blue' },
  servicos: { icon: more.server, tone: 'violet' },
  limite: { icon: more.wallet, tone: 'blue' },
  avisos: { icon: more.bell, tone: 'orange' },
  onde: { icon: 'send', tone: 'blue' },
  instalar: { icon: more.smartphone, tone: 'green' },
  conectores: { icon: more.plug, tone: 'violet' },
  cofre: { icon: more.lock, tone: 'orange' },
  backup: { icon: more.archive, tone: 'green' },
  pessoas: { icon: 'users', tone: 'violet' },
  acesso: { icon: 'shield', tone: 'orange' },
  tema: { icon: more.sunMoon, tone: 'violet' },
  idioma: { icon: more.languages, tone: 'green' },
}
