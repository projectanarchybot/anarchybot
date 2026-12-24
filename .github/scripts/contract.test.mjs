import assert from 'node:assert/strict'
import { readFileSync } from 'node:fs'
import { test } from 'node:test'

import { broken, problems, shapeOf, versionsOf } from './contract.mjs'

const ROOT = new URL('../../', import.meta.url)
const text = (path) => readFileSync(new URL(path, ROOT), 'utf8')
const source = (name) => text(`web/src/lib/${name}.ts`)

test('the contract of this commit serves every app of a contract still taken', () => {
  const found = problems({
    read: source,
    server: text('crates/server/src/contract.rs'),
    versions: versionsOf(text('published/versions')),
    shapes: (contract) => JSON.parse(text(`published/contract-${contract}.json`)),
    today: new Date(),
  })

  assert.deepEqual(found, [])
})

test('the contract of the screen is read whole, and a field taken out of it is found', () => {
  const before = shapeOf(source)
  const after = shapeOf((name) => source(name).replace('zone?: string; ', ''))

  assert.deepEqual(broken(before, before), [])
  assert.deepEqual(broken(before, after), ['tab send.start.zone: it is gone'])
})

const SMALL = `
export type Said =
  | { type: 'start'; zone?: string; open: { id: string; seq?: number }[] }
  | ({ type: 'put'; request: number } & Pick<Item, 'id' | 'name'>)
  | { type: 'take' | 'give' }
export type Item = { id: string; name: string; size: number }
export type Look = { theme: 'a' | 'b' }
export type Area = 'x' | 'y'
export const WORDS = ['u', 'v'] as const
export type Data = { count: number; note?: NonNullable<Note> }
export type Note = 'n' | null
export type Heard =
  | ({ type: 'reply'; request: number; error?: string } & Partial<Data>)
  | { type: 'changed'; look: Look['theme']; words: (typeof WORDS)[number][]; all: Record<Area, Item> }
`
const small = (written) => shapeOf(() => written, { one: ['Said', 'Heard'] })
const changed = (from, to) => {
  assert.ok(SMALL.includes(from), from)
  return broken(small(SMALL), small(SMALL.replaceAll(from, to)))
}

test('adding is free, and so is a name of a type', () => {
  for (const [from, to] of [
    ['zone?: string', 'zone?: string; extra?: number'],
    ["{ type: 'take' | 'give' }", "{ type: 'take' | 'give' | 'drop' }"],
    ["{ type: 'take' | 'give' }", "{ type: 'take' } | { type: 'give'; more?: string }"],
    ['error?: string }', 'error?: string; more: boolean }'],
    ["'a' | 'b'", "'a' | 'b' | 'c'"],
    ['Item', 'Thing'],
  ]) {
    assert.deepEqual(changed(from, to), [], to)
  }
})

test('removing, renaming, changing a type or requiring more is found', () => {
  for (const [from, to, told] of [
    ['zone?: string; ', '', /send\.start\.zone: it is gone/],
    ['zone?: string', 'zone: string', /zone: it became required/],
    ['zone?: string', 'zone?: number', /zone: a string is gone/],
    ['open:', 'opened:', /opened: it is new and required/],
    ["{ type: 'take' | 'give' }", "{ type: 'take' }", /send\.give: it is gone/],
    ["type: 'start'; ", "type: 'start'; must: string; ", /must: it is new and required/],
    ['seq?: number', 'seq?: string', /open\[\]\.seq: a number is gone/],
    ["'id' | 'name'>", "'id'>", /put\.name: it is gone/],
    ["'a' | 'b'", "'a'", /look: "b" is gone/],
    ['error?: string }', 'error?: string | null }', /error: now it may be any null/],
    ['request: number; error', 'request?: number; error', /request: it may now be left out/],
    ["type: 'changed';", "type: 'moved';", /receive\.changed: it is gone/],
    ['count: number', 'count: string', /count: now it may be any string/],
    ['NonNullable<Note>', 'Note', /note: now it may be any null/],
    ['(typeof WORDS)[number][]', 'string[]', /words\[\]: now it may be any string/],
    ["['u', 'v']", "['u']", /words\[\]: "v" is gone/],
    ["'x' | 'y'", "'x'", /all\.y: it is gone/],
  ]) {
    assert.match(changed(from, to).join('\n'), told, to)
  }
})

/** The two sources that say the numbers, and nothing else of them. */
const numbers = (screen, server = screen) => ({
  read: () => `export const CONTRACT = ${screen[0]}\nexport const LEAST_CONTRACT = ${screen[1]}`,
  server: `const SPEAKS: u32 = ${server[0]};\npub(crate) const LEAST: u32 = ${server[1]};`,
})

test('the screen and the server say the same numbers', () => {
  const found = problems({ ...numbers([2, 1], [1, 1]), versions: [], today: new Date() })

  assert.match(found.join(), /numbers .* differ/)
})

test('a contract is only left behind six months after it was last published', () => {
  const versions = versionsOf('# what went out\n1.0.0 2026-12-01 1\n1.1.0 2027-01-15 1\n')
  const on = (today) => problems({ ...numbers([2, 2]), versions, today: new Date(today) })

  assert.match(on('2027-07-01').join(), /contract 1 was still published on 2027-01-15/)
  assert.deepEqual(on('2027-07-20'), [])
})
