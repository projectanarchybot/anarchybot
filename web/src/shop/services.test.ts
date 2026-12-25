import { readdirSync, readFileSync } from 'node:fs'
import { expect, test } from 'vitest'
import table from '../../../crates/core/src/services.json' with { type: 'json' }
import en from '../lib/words/pages/services-en'
import pt from '../lib/words/pages/services-pt'

/** Read by its key, it is of the store without being in the table of what is entered. */
const BY_KEY = 'asaas'

const keys = table.services.map((one) => one.key)
const read = (path: string) => readFileSync(new URL(`../../../${path}`, import.meta.url), 'utf8')

test('every service of the store is told of in both languages, whole', () => {
  for (const words of [pt, en]) {
    expect(Object.keys(words).sort()).toEqual([...keys, BY_KEY].sort())
    expect(Object.values(words).filter((one) => one.length !== 5 || one.some((part) => part.trim() === ''))).toEqual([])
  }
})

test('every mark of the store is of a service and says where it came from', () => {
  const marks = readdirSync(new URL('../brands/store/', import.meta.url)).map((file) => file.replace(/\.webp$/, ''))
  expect(marks.filter((mark) => !keys.includes(mark))).toEqual([])
  expect([...read('docs/brands-store.md').matchAll(/^\| `([^`]+)`/gm)].map((match) => match[1]).sort()).toEqual(marks.sort())
})
