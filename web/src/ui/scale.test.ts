import { readdirSync, readFileSync } from 'node:fs'
import { expect, test } from 'vitest'

const SOURCES = new URL('../', import.meta.url)
const read = (path: string) => readFileSync(new URL(path, SOURCES), 'utf8')

// Catches a size of letters that is not in the design: its class does nothing, and the words take the size around them.
test('every size of letters used is one of the design', () => {
  const sizes = new Set([...read('app.css').matchAll(/^ {2}--text-(\d+):/gm)].map(([, size]) => size))
  expect(sizes.size).toBeGreaterThan(5)
  const screens = readdirSync(SOURCES, { recursive: true, encoding: 'utf8' }).filter((path) => path.endsWith('.svelte'))
  const unknown = screens.flatMap((path) => [...read(path.replaceAll('\\', '/')).matchAll(/\btext-(\d+)\b/g)].filter(([, size]) => !sizes.has(size)).map(([name]) => `${path}: ${name}`))
  expect(unknown).toEqual([])
})
