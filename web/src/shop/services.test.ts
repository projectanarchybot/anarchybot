import { readdirSync, readFileSync } from 'node:fs'
import { expect, test } from 'vitest'
import table from '../../../crates/core/src/services.json' with { type: 'json' }
import en from '../lib/words/pages/services-en'
import pt from '../lib/words/pages/services-pt'
import { ownOf, SERVICES, servicesOf } from './services'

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

test('a list says a service anew where it stands, adds at the end and leaves the rest', () => {
  const [first] = SERVICES
  const store = { services: [{ ...first!, name: 'Another name' }, { ...first!, key: 'new-one' }] }

  const listed = servicesOf(store)

  expect(listed.map((one) => one.key)).toEqual([...SERVICES.map((one) => one.key), 'new-one'])
  expect(listed[0]!.name).toBe('Another name')
  expect(listed[1]).toBe(SERVICES[1])
  expect(servicesOf(store)).toBe(listed)
  expect(servicesOf(undefined)).toEqual(SERVICES)
})

test('what was added with the address of a service of this computer is not of the person alone', () => {
  const local = SERVICES.find((one) => one.enters === 'local')!
  const added = (address: string) => ({ id: address, name: 'One', address, on: true })

  expect(ownOf([added(local.address), added('https://own.example/mcp')]).map((one) => one.address)).toEqual(['https://own.example/mcp'])
})
