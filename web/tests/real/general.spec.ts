import { expect } from '@playwright/test'
import { VERSION } from '../../version'
import { begin, createAgent, enter, go, press, test } from './server'

test('the general settings are kept by the server, and a plan is a request like the others', async ({ page, server }) => {
  await enter(page, server)
  await createAgent(page, 'Nina')
  await go(page, '#/configuracoes')
  const card = (name: string) => page.getByRole('region', { name })
  await expect(card('O programa')).toContainText(`Versão ${VERSION}`)

  await press(page, 'Mudar quantos ao mesmo tempo')
  const form = page.getByRole('dialog', { name: 'Quantos ao mesmo tempo' })
  await form.getByRole('radio', { name: '2' }).check()
  await form.getByRole('button', { name: 'Salvar' }).click()
  await card('Horário').getByRole('combobox', { name: 'Fuso' }).selectOption('Asia/Tokyo')
  await press(page, 'Ver: Pesquisar na internet')
  const web = page.getByRole('dialog', { name: 'Pesquisar na internet' })
  await web.getByRole('radio', { name: 'Sim' }).check()
  await web.getByRole('button', { name: 'Igualar Nina' }).click()
  await web.getByRole('button', { name: 'Mudar 1' }).click()
  await expect(web).toHaveCount(0)
  await press(page, 'Mudar horário e tipo de versão')
  const updates = page.getByRole('dialog', { name: 'Atualizações' })
  await updates.getByRole('radio', { name: /Só de madrugada/ }).check()
  await updates.getByRole('button', { name: 'Salvar' }).click()
  await expect(updates).toHaveCount(0)

  await page.reload()
  await expect(card('Ritmo dos bots')).toContainText('2 de cada vez')
  await expect(card('O programa')).toContainText('Só de madrugada, só as estáveis')
  await expect(card('Horário').getByRole('combobox', { name: 'Fuso' })).toHaveValue('Asia/Tokyo')
  await expect(card('Padrão dos bots').getByRole('button', { name: 'Desfazer a última mudança' })).toBeVisible()

  await begin(page, 'tool plan_show {"plan":"Primeiro juntar as contas"}')
  await press(page, 'Autorizar')
  await expect(page.locator('article').last()).toContainText('ok:')
})
