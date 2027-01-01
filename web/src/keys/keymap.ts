/** Every key of the program, those that can be changed and those that cannot, and how each is written. */
import { t } from '../lib/page-texts'
import { DEFAULT_KEYS, type KeyAction, type Keys } from '../lib/way'

/** As they are, listed to be known. `combo` is what clashes with a changed key. */
export const FIXED = [
  { name: 'help', keys: ['?'], combos: ['?'] },
  { name: 'close', keys: ['Escape'], combos: ['Escape'] },
  { name: 'send', keys: ['Enter'], combos: ['Enter'] },
  { name: 'line', keys: ['Shift', 'Enter'], combos: ['S-Enter'] },
  { name: 'choose', keys: ['↑', '↓', 'Enter'], combos: [] },
  { name: 'menu', keys: ['Shift', 'F10'], combos: ['S-F10'] },
  { name: 'card', keys: ['←', '↑', '↓', '→'], combos: [] },
  { name: 'reorder', keys: ['↑', '↓'], combos: [] },
  { name: 'picture', keys: ['←', '→', '+', '−', '0'], combos: [] },
  { name: 'chart', keys: ['←', '→'], combos: [] },
  { name: 'cell', keys: ['Enter', 'F2'], combos: ['F2'] },
  { name: 'mute', keys: ['M'], combos: ['M'] },
  { name: 'hold', keys: ['Space'], combos: ['Space'] },
  { name: 'screen', keys: ['Shift', 'Escape'], combos: ['S-Escape'] },
  { name: 'terminal', keys: ['Ctrl', 'Shift', 'X'], combos: ['C-S-X'] },
] as const

export type KeyName = KeyAction | (typeof FIXED)[number]['name']

/** Opens a window or closes a tab: the page is never told, or cannot keep it. */
const BROWSER = ['C-N', 'C-T', 'C-W', 'C-Q', 'C-S-N', 'C-S-T', 'C-S-W', 'C-S-Q', 'C-Tab', 'C-S-Tab', 'C-PageUp', 'C-PageDown', 'A-F4', 'F5', 'F11', 'F12']
/** Moving about, confirming and copying. */
const SCREEN = ['Tab', 'S-Tab', 'Backspace', 'ArrowUp', 'ArrowDown', 'ArrowLeft', 'ArrowRight', 'C-A', 'C-C', 'C-V', 'C-X', 'C-Z']

export type Refusal = { why: 'browser' | 'screen' } | { why: 'clash'; with: KeyName }

export function refusalOf(action: KeyAction, combo: string, changed: Keys = {}): Refusal | undefined {
  if (BROWSER.includes(combo)) return { why: 'browser' }
  const taken = (Object.keys(DEFAULT_KEYS) as KeyAction[]).find((other) => other !== action && (changed[other] ?? DEFAULT_KEYS[other]) === combo)
  const fixed = FIXED.find(({ combos }) => (combos as readonly string[]).includes(combo))
  const other = taken ?? fixed?.name
  if (other) return { why: 'clash', with: other }
  if (SCREEN.includes(combo)) return { why: 'screen' }
}

const HELD: Record<string, string> = { C: 'Ctrl', A: 'Alt', S: 'Shift' }

/** How one key is written on a key. */
export function keyLabel(key: string): string {
  const named: Record<string, string> = {
    Escape: 'Esc',
    Period: '.',
    Comma: ',',
    Slash: '/',
    Semicolon: ';',
    Quote: "'",
    BracketLeft: '[',
    BracketRight: ']',
    Backslash: '\\',
    Minus: '-',
    Equal: '=',
    Backquote: '`',
    ArrowUp: '↑',
    ArrowDown: '↓',
    ArrowLeft: '←',
    ArrowRight: '→',
  }
  // The only one that is a word, which is there once a page has asked for its words.
  return key === 'Space' ? t.keys.space : (named[key] ?? key.replace(/^(Key|Digit|Numpad)/, ''))
}

/** The keys of a combination as they are drawn, one by one. */
export const capsOf = (combo: string): string[] => combo.split('-').map((part, at, parts) => (at < parts.length - 1 ? HELD[part]! : keyLabel(part)))
