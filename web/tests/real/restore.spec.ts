import { readdir, writeFile } from 'node:fs/promises'
import { join } from 'node:path'
import { expect } from '@playwright/test'
import { begin, createAgent, test, enter } from './server'

const oneLine = (about: string) => new RegExp(`^[^\\n]*${about}[^\\n]*\\n$`)

test('a backup brings back what there was, from the command line', async ({ page, server }) => {
  await enter(page, server)
  await createAgent(page, 'Nina')
  await begin(page, 'echo Antes')
  const answer = page.locator('article').last()
  await expect(answer).toContainText('Antes')
  const folder = join(server.home, 'data/backups')
  const copies = async () => (await readdir(folder)).filter((name) => name.endsWith('.db')).sort()
  // The server makes one by itself when it first starts.
  await expect.poll(copies).toHaveLength(1)
  await page.evaluate(() => (location.hash = '#/configuracoes/servidor'))
  await page.getByRole('button', { name: 'Executar agora' }).click()
  await expect.poll(copies).toHaveLength(2)
  const backup = join(folder, (await copies()).at(-1)!)
  await begin(page, 'echo Depois')
  await expect(answer).toContainText('Depois')

  const running = await server.restore(backup)
  expect(running.code).toBe(1)
  expect(running.said).toMatch(oneLine('already open in another server'))

  // No signal asks a program to end in Windows: it is ended at once, and there is no code of its own.
  expect(await server.stop('SIGTERM')).toBe(process.platform === 'win32' ? null : 0)
  const nonsense = join(server.home, 'nonsense.db')
  await writeFile(nonsense, 'not a database at all')
  const refused = await server.restore(nonsense)
  expect(refused.code).toBe(1)
  expect(refused.said).toMatch(oneLine('not a database'))

  const restored = await server.restore(backup)
  expect(restored.code).toBe(0)
  expect(restored.said).toMatch(oneLine('Restored'))

  await server.run()
  await page.goto(server.link)
  await expect(page.getByRole('link', { name: /Antes/ }).first()).toBeVisible()
  await expect(page.getByRole('link', { name: /Depois/ })).toHaveCount(0)
})
