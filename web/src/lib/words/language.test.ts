import { describe, expect, it } from 'vitest'

const FILES = import.meta.glob(['./**/*.ts', './**/*.json', '!./**/*.test.ts', '!./for-tests.ts'], {
  query: '?raw',
  import: 'default',
  eager: true,
}) as Record<string, string>

/** Each language, by the files written in it. */
const OF = { pt: /(^|[/-])pt\.(ts|json)$/, en: /(^|[/-])en\.(ts|json)$/, es: /(^|[/-])es\.(ts|json)$/ }

/**
 * Words that give a bot a body or talk as a friend would. Only what is never right in this program is here: a word
 * with an honest use, as the sleeping of a computer, is left to whoever reviews.
 */
const FORBIDDEN = {
  pt: ['pensando', 'dormindo', 'descansando', 'prontinho', 'ops', 'beleza', 'não consegui', 'não concluído'],
  en: ['asleep', 'oops', 'all set!', 'i couldn’t', 'i could not', 'your yes'],
  es: ['pensando', 'durmiendo', 'descansando', 'listo!', 'ups', 'no pude', 'tu sí'],
}

/** What is said, without the comments and the names of the keys. */
function said(source: string): string[] {
  const code = source.replace(/^\s*(\/\/|\/?\*).*$/gm, '')
  return code.match(/'(\\.|[^'\\\n])*'|"(\\.|[^"\\\n])*"|`(\\.|[^`\\])*`/g) ?? []
}

const LETTER = '\\p{L}'

describe('the language of the words', () => {
  it.each(Object.entries(OF))('has none of the forbidden words in %s', (language, named) => {
    const words = FORBIDDEN[language as keyof typeof FORBIDDEN]
    const banned = new RegExp(`(?<!${LETTER})(${words.join('|')})(?!${LETTER})`, 'iu')
    const files = Object.entries(FILES).filter(([path]) => named.test(path))
    expect(files.length).toBeGreaterThan(5)
    const found = files.flatMap(([path, source]) =>
      said(source)
        .filter((text) => banned.test(text))
        .map((text) => `${path}: ${text}`),
    )
    expect(found).toEqual([])
  })
})
