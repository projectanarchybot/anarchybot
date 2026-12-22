import type { SettingsGroup } from '../lib/route'
import type { IconName } from '../ui/icons'

/** Every card of the settings. The ones that are not a group show on a phone inside another screen. */
export type CardName = SettingsGroup | 'tema' | 'idioma' | 'onde' | 'instalar'

type Look = { icon: IconName; tone: 'blue' | 'violet' | 'green' | 'orange' }

export const groupLooks: Record<CardName, Look> = {
  modelos: { icon: 'cpu', tone: 'blue' },
  servicos: { icon: 'server', tone: 'violet' },
  limite: { icon: 'wallet', tone: 'blue' },
  avisos: { icon: 'bell', tone: 'orange' },
  onde: { icon: 'send', tone: 'blue' },
  instalar: { icon: 'smartphone', tone: 'green' },
  conectores: { icon: 'plug', tone: 'violet' },
  cofre: { icon: 'lock', tone: 'orange' },
  backup: { icon: 'archive', tone: 'green' },
  acesso: { icon: 'shield', tone: 'orange' },
  tema: { icon: 'sunMoon', tone: 'violet' },
  idioma: { icon: 'languages', tone: 'green' },
}
