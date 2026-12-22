import type { SettingsGroup } from '../lib/route'
import type { IconName } from '../ui/icons'

type Look = { icon: IconName; tone: 'blue' | 'violet' | 'green' | 'orange' }

export const groupLooks: Record<SettingsGroup | 'tema' | 'idioma', Look> = {
  modelos: { icon: 'cpu', tone: 'blue' },
  servicos: { icon: 'server', tone: 'violet' },
  limite: { icon: 'wallet', tone: 'blue' },
  conectores: { icon: 'plug', tone: 'violet' },
  cofre: { icon: 'lock', tone: 'orange' },
  backup: { icon: 'archive', tone: 'green' },
  acesso: { icon: 'shield', tone: 'orange' },
  tema: { icon: 'sunMoon', tone: 'violet' },
  idioma: { icon: 'languages', tone: 'green' },
}
