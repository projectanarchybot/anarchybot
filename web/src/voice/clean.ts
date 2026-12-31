/**
 * What was dictated without what was only hesitation: the "é..." and "hum" of who is thinking, and
 * a beginning said twice. By rules written here, never by a model, and when in doubt it stays: no
 * number, name or word that may mean something is taken out.
 */
import type { Language } from '../lib/preferences'

/** A word and what was written around it. */
type Piece = { before: string; word: string; after: string }

const FILLERS: Record<Language, RegExp> = {
  pt: /^(é{2,}|e{3,}|hu+m+|h?m{2,}|ã+h+|hã+|ahn+|uh+m*)$/i,
  es: /^(e{2,}h*|e+h+m*|e+m{2,}|h?m{2,})$/i,
  en: /^(u+m+|u+h+m*|e+r+m*|h+m{2,}|hm+)$/i,
}

/** A repeated run that begins with one of these is a false start. Not the words said twice on purpose. */
const BEGINNINGS: Record<Language, string> = {
  pt: 'eu você ele ela nós a o os as de em para pra com mas então quando se como vou quero preciso queria acho meu minha esse essa isso tem pode',
  es: 'yo tú él ella nosotros a el la los las de en para con pero entonces si como voy quiero necesito creo mi ese esa eso tiene puede',
  en: 'i the a we you he she it they and but can could my this i’m we’re let’s',
}
/** These are never said twice in a row, wherever they are. */
const NEVER_TWICE: Record<Language, string> = { pt: 'eu o do da para pra com em', es: 'yo el del para con en', en: 'i the and' }

const PORTUGUESE = /[ãõçáàâéêíóôú]|(^|\s)(não|que|uma|para|você)(\s|$)/i

const PIECE = /^([«"“'(¿¡]*)(.*?)([.,;:!?…"”'»)]*)$/u
/** What ends a sentence, so that the next word begins one. */
const ENDS = /[.!?…]/
/** What may stand between a word and the same word said again. */
const HESITATES = /^(,|…|\.\.\.)?$/

const plain = (piece: Piece) => piece.word.toLowerCase().replaceAll("'", '’')

function isFiller(piece: Piece, language: Language): boolean {
  if (piece.after.includes('?')) return false
  // "É" alone is a word; said while thinking, it trails off.
  if (language === 'pt' && piece.word.toLowerCase() === 'é') return /^(…|\.\.)/.test(piece.after)
  // All capitals is a name of something, such as "ER".
  if (piece.word.length > 1 && piece.word === piece.word.toUpperCase()) return false
  return FILLERS[language].test(piece.word)
}

/** How many pieces from `at` are said again right after, as a false start. */
function repeated(pieces: Piece[], at: number, begins: boolean, language: Language): number {
  const among = (words: string) => words.split(' ').includes(plain(pieces[at]!))
  for (let length = begins ? 3 : 1; length > 0; length--) {
    if (at + length * 2 > pieces.length || !among(begins ? BEGINNINGS[language] : NEVER_TWICE[language])) continue
    const same = Array.from({ length }, (_, offset) => [pieces[at + offset]!, pieces[at + length + offset]!] as const).every(
      ([one, again], offset) => !/\d/.test(one.word) && plain(one) === plain(again) && (offset < length - 1 ? one.after === '' : HESITATES.test(one.after)),
    )
    if (same) return length
  }
  return 0
}

export function cleanSaid(said: string, language: Language): string {
  const spoken = language === 'en' && PORTUGUESE.test(said) ? 'pt' : language
  const pieces: Piece[] = said
    .split(/\s+/)
    .filter(Boolean)
    .map((one) => {
      const [, before = '', word = '', after = ''] = PIECE.exec(one)!
      return { before, word, after }
    })

  const kept: Piece[] = []
  /** The next word kept takes the capital of one that went from the start of its sentence. */
  let capital = false
  let changed = false
  for (let at = 0; at < pieces.length; at++) {
    const previous = kept.at(-1)
    const begins = !previous || ENDS.test(previous.after)
    const piece = pieces[at]!
    if (isFiller(piece, spoken)) {
      changed = true
      capital ||= begins
      // The end of a sentence stays with the word before.
      if (previous && /[.!?]$/.test(piece.after) && !/^(…|\.\.)/.test(piece.after) && !ENDS.test(previous.after)) {
        previous.after = piece.after
      }
      continue
    }
    const again = repeated(pieces, at, begins, spoken)
    if (again > 0) {
      changed = true
      capital ||= begins
      at += again - 1
      continue
    }
    if (capital) piece.word = piece.word.charAt(0).toUpperCase() + piece.word.slice(1)
    capital = false
    kept.push({ ...piece })
  }
  if (!changed || kept.length === 0) return said
  return kept.map((piece) => piece.before + piece.word + piece.after).join(' ')
}
