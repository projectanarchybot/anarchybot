/**
 * What of a person's own way the first screen needs before the server says it: the keys they
 * changed and the screen it opens on. It is kept on this device as it last came.
 */
import { apps } from './apps'
import type { OwnWay } from './protocol'
import { remembered } from './storage'

const KEPT = 'anarchy.way'

/** What each key of the program does, and what is pressed as it comes. */
export const DEFAULT_KEYS = { search: 'C-K', note: 'N', dictate: 'C-S-Space', next: 'C-S-Period', previous: 'C-S-Comma' } as const
export type KeyAction = keyof typeof DEFAULT_KEYS
export type Keys = Partial<Record<string, string>>

export type Pressed = { key: string; code: string; ctrlKey: boolean; metaKey: boolean; altKey: boolean; shiftKey: boolean }

/** `undefined` before anything came from the server to this device. */
export function keptWay(): OwnWay | undefined {
  try {
    return (JSON.parse(remembered.read(KEPT) ?? 'null') as OwnWay | null) ?? undefined
  } catch {
    return undefined
  }
}

export const keepWay = (way: OwnWay = {}): void => remembered.write(KEPT, JSON.stringify(way))

/**
 * One name for a combination. Shift counts only with Ctrl or Alt: a letter alone is the same
 * with it, as it always was.
 */
export function comboOf({ key, code, ctrlKey, metaKey, altKey, shiftKey }: Pressed): string {
  const chord = ctrlKey || metaKey
  const name = /^[a-z]$/i.test(key) ? key.toUpperCase() : code
  return `${chord ? 'C-' : ''}${altKey ? 'A-' : ''}${shiftKey && (chord || altKey) ? 'S-' : ''}${name}`
}

export function actionFor(event: Pressed, changed: Keys = {}): KeyAction | undefined {
  const combo = comboOf(event)
  return (Object.keys(DEFAULT_KEYS) as KeyAction[]).find((action) => (changed[action] ?? DEFAULT_KEYS[action]) === combo)
}

/** Where entering leads, for who chose another screen than home. */
export const opening = (way: OwnWay | undefined): string | undefined => apps.find((one) => one.key === way?.opens)?.href
