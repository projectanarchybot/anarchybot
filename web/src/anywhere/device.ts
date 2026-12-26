/** A device by the name the server gives it from what its browser says: "Chrome · Android". */
import { t } from '../lib/page-texts'
import { more } from '../ui/moreIcons'

const system = (device: string): string => device.split(' · ').at(-1) ?? ''
const PHONES = ['Android', 'iPhone', 'iPad', 'Wear OS']

export function kindOf(device: string): string {
  const kinds: Partial<Record<string, string>> = t.arrival.device
  return kinds[system(device)] ?? t.arrival.otherDevice
}

export const tileOf = (device: string) =>
  PHONES.includes(system(device)) ? ({ icon: more.smartphone, tone: 'violet' } as const) : ({ icon: more.monitor, tone: 'blue' } as const)
