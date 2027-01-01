/**
 * Passwords and keys in what is about to be sent, looked for on this side alone. The shapes of the keys are the same
 * table the server covers them by; on top of it, what is written right after "senha:" and the like.
 */
import table from '../../../crates/store/src/said.json' with { type: 'json' }
import shapes from '../../../crates/store/src/shapes.json' with { type: 'json' }

export type Found = { from: number; to: number }

const CHARS: Record<string, string> = { upper: 'A-Z0-9', alnum: 'A-Za-z0-9', word: 'A-Za-z0-9_', url: 'A-Za-z0-9_\\-', dotted: 'A-Za-z0-9_\\-.' }

type Shape = { prefix: string; least: number; most?: number; chars: string; digit?: boolean; dots?: number }

const KEYS = (shapes as Shape[]).map((shape) => ({
  ...shape,
  at: new RegExp(`(?<![A-Za-z0-9])${shape.prefix.replace(/[.]/g, '\\.')}[${CHARS[shape.chars]}]*`, 'g'),
}))

/** The key of a bot of Telegram, and the password written inside an address. */
const WHOLE = [/(?<![A-Za-z0-9])\d{8,10}:[A-Za-z0-9_-]{35}(?![A-Za-z0-9_-])/dg, /:\/\/[^\s/?#"'<>:@]*:([^\s/?#"'<>]+)@/dg]

const PRIVATE_KEY = /-----BEGIN [^\n]*PRIVATE KEY-----(?:[\s\S]*?PRIVATE KEY-----|[\s\S]*)/dg

/** Each of these as it is written, in one group of a pattern. */
const anyOf = (words: string[]): string => words.map((word) => word.replace(/[.*+?^${}()|[\]\\]/g, '\\$&')).join('|')

/** The word that says what comes, what may stand between it and the mark, the mark and what was written after it. */
const SAID = new RegExp(
  `(?<!\\p{L})(?:${anyOf(table.labels)})(?!\\p{L})(?:[ \\t]+[\\p{L}\\p{N}.-]+){0,${table.words}}?[ \\t]*` +
    `(${anyOf(table.marks)}|(?<=[ \\t])(?:${anyOf(table.verbs)})(?!\\p{L}))[ \\t]*("[^"\\n]{3,}"|'[^'\\n]{3,}'|“[^”\\n]{3,}”|\\S+)`,
  'dgiu',
)

/** What a password is made of and a word of a sentence is not. */
function looksMade(value: string): boolean {
  if (value.length < 4 || /^https?:\/\//i.test(value)) return false
  const digits = value.replace(/\D/g, '').length
  return digits >= 4 || (digits > 0 && /\p{L}/u.test(value)) || /[^\p{L}\p{N}\-/'’.]/u.test(value) || /\p{Ll}\p{Lu}/u.test(value)
}

function said(text: string): Found[] {
  return [...text.matchAll(SAID)].flatMap((match) => {
    let [from, to] = match.indices![2]!
    // What stands for a password, as `<yours>` does, is none.
    const standsForOne = (value: string) => /^[[<●]/.test(value)
    if (/^(?:".*"|'.*'|“.*”)$/.test(match[2]!)) return standsForOne(match[2]!.slice(1)) ? [] : [{ from: from + 1, to: to - 1 }]
    while (to > from && /[.,;:!?)\]]/.test(text[to - 1]!)) to -= 1
    const value = text.slice(from, to)
    // Alone to the end of its line, after a colon or an equals sign, even a plain word is what was asked.
    const alone = table.marks.includes(match[1]!) && value.length >= 4 && /^[.!]?[ \t]*(?:\n|$)/.test(text.slice(to))
    return !standsForOne(value) && (alone || looksMade(value)) ? [{ from, to }] : []
  })
}

function keys(text: string): Found[] {
  return KEYS.flatMap(({ at, prefix, least, most, digit, dots = 0 }) =>
    [...text.matchAll(at)].flatMap((match) => {
      // The full stop of the sentence is not of the key.
      const key = match[0].replace(/\.+$/, '')
      const tail = key.slice(prefix.length)
      const holds = tail.length >= least && tail.length <= (most ?? Infinity) && (!digit || /\d/.test(tail)) && tail.split('.').length > dots
      return holds ? [{ from: match.index, to: match.index + key.length }] : []
    }),
  )
}

/** Where a password or a key seems to stand, apart from one another and in order. */
export function spot(text: string): Found[] {
  const written = [...WHOLE, PRIVATE_KEY].flatMap((pattern) =>
    [...text.matchAll(pattern)].map((match) => {
      const [from, to] = match.indices![1] ?? match.indices![0]!
      return { from, to }
    }),
  )
  const all = [...keys(text), ...written, ...said(text)].sort((a, b) => a.from - b.from || b.to - a.to)
  const found: Found[] = []
  for (const one of all) {
    const last = found.at(-1)
    if (last && one.from < last.to) last.to = Math.max(last.to, one.to)
    else found.push(one)
  }
  return found
}
