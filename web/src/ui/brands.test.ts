import { readFileSync } from 'node:fs'
import { expect, test } from 'vitest'
import { brands, markAt, markOf } from './brands'

const read = (path: string) => readFileSync(new URL(`../../../${path}`, import.meta.url), 'utf8')
const found = (text: string, what: RegExp) => [...text.matchAll(what)].map((match) => match[1] ?? '')

test('every tool and service the program knows has the mark of its company', () => {
  const tools = found(read('crates/core/src/acp_tools/list.rs'), /^ {8}id: "([^"]+)"/gm)
  const services = found(read('crates/core/src/ready_services.rs'), /^ {8}key: "([^"]+)"/gm)
  expect(tools).toContain('goose')
  expect(services).toContain('hostinger')
  expect(['claude', 'codex', 'telegram', 'whatsapp', ...tools, ...services].filter((known) => !markOf(known))).toEqual([])
})

test('every mark says where it came from', () => {
  expect(found(read('docs/brands.md'), /^\| `([^`]+)`/gm).sort()).toEqual(Object.keys(brands).sort())
})

test('a service is known by its address, never by part of another', () => {
  expect(markAt('https://openrouter.ai/api/v1')).toBe(brands.openrouter)
  expect(markAt('https://api.openai.com/v1')).toBe(brands.openai)
  expect(markAt('https://openai.com.example.com/v1')).toBeUndefined()
  expect(markAt('https://notopenai.com')).toBeUndefined()
  expect(markAt('openai')).toBeUndefined()
})
