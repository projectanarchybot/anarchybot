import { spawn, type ChildProcess } from 'node:child_process'
import { join } from 'node:path'
import { createInterface } from 'node:readline'
import { expect, type Page } from '@playwright/test'
import { begin, createAgent, enter, PROGRAMS, test } from './server'

/** The calendar and the e-mail that only pretend, and where they are. */
async function pretended(): Promise<{ program: ChildProcess; at: Record<string, string> }> {
  const program = spawn(join(PROGRAMS, 'fake-servers'), [], { stdio: ['ignore', 'pipe', 'inherit'] })
  const at: Record<string, string> = {}
  for await (const line of createInterface({ input: program.stdout })) {
    const [name, where] = line.split(' ')
    at[name!] = where!
    if (at.smtp) break
  }
  return { program, at }
}

const press = (page: Page, name: string) => page.getByRole('button', { name, exact: true }).click()

/** The password both of them take. */
const PASSWORD = 'senha-do-app'

test('a calendar and an e-mail account are linked, written in and sent from', async ({ page, server }) => {
  const { program, at } = await pretended()
  try {
    await enter(page, server)
    await page.evaluate(() => (location.hash = '#/agenda'))
    await press(page, 'Outro servidor')
    await page.getByLabel('Endereço do servidor').fill(at.calendar!)
    await page.getByLabel('Usuário').fill('ana')
    await page.getByLabel('Senha de aplicativo').fill(PASSWORD)
    await press(page, 'Conectar')
    await expect(page.getByRole('button', { name: /Reunião/ })).toBeVisible()

    await press(page, 'Agendar')
    const form = page.getByRole('dialog', { name: 'Agendar' })
    await form.getByLabel('Nome', { exact: true }).fill('Café')
    await form.getByLabel('Começa (vazio para o dia todo)').fill('08:00')
    await form.getByRole('button', { name: 'Salvar' }).click()
    await expect(page.getByRole('button', { name: /Café/ })).toBeVisible()

    await page.evaluate(() => (location.hash = '#/email'))
    await press(page, 'Outro servidor')
    await page.getByLabel('Seu e-mail').fill('ana@example.com')
    await page.getByLabel('Senha de aplicativo').fill(PASSWORD)
    for (const [group, port] of [
      ['Para receber', at.imap!],
      ['Para enviar', at.smtp!],
    ] as const) {
      const fields = page.getByRole('group', { name: group })
      await fields.getByLabel('Servidor').fill('127.0.0.1')
      await fields.getByLabel('Porta').fill(port)
    }
    await press(page, 'Conectar')
    await page.getByRole('link', { name: 'Rita', exact: true }).click()
    await expect(page.getByText('Vem almoçar?')).toBeVisible()
    await press(page, 'Responder')
    await page.getByRole('textbox', { name: 'Texto', exact: true }).fill('Vou sim.')
    await press(page, 'Enviar')
    await expect(page.getByRole('textbox', { name: 'Texto', exact: true })).toHaveCount(0)
    await expect(page.getByRole('alert')).toHaveCount(0)

    // What leaves is asked every time, so its request offers no "always". Only a bot given the calendar writes in it.
    await createAgent(page, 'Nina', { calendar: true })
    await begin(page, `tool calendar_put {"title":"Jantar","start":"${new Date(Date.now() + 3 * 86_400_000).toISOString().slice(0, 10)}T20:00"}`)
    await expect(page.getByRole('button', { name: 'Somente nesta solicitação' })).toBeVisible()
    await expect(page.getByRole('button', { name: 'Sempre nesta conversa' })).toHaveCount(0)
  } finally {
    program.kill('SIGKILL')
  }
})
