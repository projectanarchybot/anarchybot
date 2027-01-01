import { expect } from '@playwright/test'
import { begin, createAgent, enter, test } from './server'

test('an answer reported is seen by who takes care of the server, until it is seen to', async ({ page, server }) => {
  await enter(page, server)
  await createAgent(page, 'Nina')
  await begin(page, 'echo Girassol.')
  const answer = page.locator('article').filter({ hasText: 'Girassol.' }).last()
  await answer.hover()
  await answer.getByRole('button', { name: 'Opções da mensagem' }).click()
  await page.getByRole('button', { name: 'Denunciar resposta' }).click()
  const dialog = page.getByRole('dialog', { name: 'Denunciar resposta' })
  await dialog.getByRole('button', { name: 'Denunciar' }).click()
  await expect(dialog.getByRole('status')).toHaveText('Denúncia enviada.')
  await dialog.getByRole('button', { name: 'Fechar' }).last().click()

  await page.evaluate(() => (location.hash = '#/configuracoes/denuncias'))
  const reports = page.getByRole('region', { name: 'Respostas denunciadas' })
  await expect(reports.getByText('Girassol.')).toBeVisible()
  await reports.getByRole('button', { name: 'Resolvido' }).click()
  await expect(reports).toHaveCount(0)
})
