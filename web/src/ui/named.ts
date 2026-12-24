/** A drawing by the name the server says. */
import { icons, type IconName, type IconSource } from './icons'
import { more } from './moreIcons'

export function iconNamed(name: string): IconSource {
  if (name in icons) return name as IconName
  return (more as Record<string, IconSource>)[name] ?? 'users'
}
