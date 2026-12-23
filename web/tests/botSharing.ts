import { mkdir, writeFile } from 'node:fs/promises'
import { expect, test, type Page } from '@playwright/test'

/** The menu of the last answer on screen, and the proposal it leads to. */
export async function learning(page: Page): Promise<void> {
  const answer = page.locator('article').filter({ has: page.getByRole('button', { name: 'Opções da mensagem' }) }).last()
  await answer.hover()
  await answer.getByRole('button', { name: 'Opções da mensagem' }).click()
  await page.getByRole('button', { name: 'Aprenda a fazer isto' }).click()
  await expect(page.getByRole('dialog').getByText('Entrar na página da luz')).toBeVisible()
}

export async function takingAlong(page: Page): Promise<void> {
  await page.getByRole('button', { name: 'Mais', exact: true }).click()
  await page.getByRole('button', { name: 'Baixar o arquivo' }).click()
  await expect(page.getByRole('dialog').getByText('4 coisas aprendidas')).toBeVisible()
}

export async function receiving(page: Page): Promise<void> {
  await page.getByLabel('Tenho um arquivo').setInputFiles({ name: 'dora.bot.json', mimeType: 'application/json', buffer: Buffer.from('{"anarchyBots":1,"bots":[]}') })
  await expect(page.getByRole('dialog').getByRole('heading', { name: 'Dora' })).toBeVisible()
}

/** A folder as another program keeps it, made where the test may write. */
export async function bringingFolder(page: Page): Promise<void> {
  const folder = test.info().outputDir
  await mkdir(folder, { recursive: true })
  await writeFile(`${folder}/AGENTS.md`, '# Ajudante da casa\n')
  // Chrome opens no chooser of folders in a window under 400 wide, and a phone is narrower.
  const size = page.viewportSize()!
  await page.setViewportSize({ ...size, width: Math.max(size.width, 400) })
  await page.getByLabel('Trazer de outro programa').setInputFiles(folder)
  await expect(page.getByRole('dialog').getByRole('checkbox', { name: /Ajudante da casa/ })).toBeChecked()
  await page.setViewportSize(size)
}
