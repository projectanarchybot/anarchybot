import { expect } from '@playwright/test'
import { VERSION } from '../../version'
import { programOptions } from '../regions'
import { begin, createAgent, enter, go, press, test } from './server'

test('the general settings are kept by the server, and a plan is a request like the others', async ({ page, server }) => {
  await enter(page, server)
  await createAgent(page, 'Nina')
  const section = (name: string) => go(page, `#/configuracoes/${name}`)
  await section('servidor')
  const card = (name: string) => page.getByRole('region', { name })
  await expect(card('O programa')).toContainText(`Versão ${VERSION}`)

  await section('bots')
  await press(page, 'Mudar quantos ao mesmo tempo')
  const form = page.getByRole('dialog', { name: 'Quantos ao mesmo tempo' })
  await form.getByRole('radio', { name: '2' }).check()
  await form.getByRole('button', { name: 'Salvar' }).click()
  await section('horario')
  await card('Horário').getByRole('combobox', { name: 'Fuso' }).selectOption('Asia/Tokyo')
  await section('provedores')
  await press(page, 'Ver: Pesquisar na internet')
  const web = page.getByRole('dialog', { name: 'Pesquisar na internet' })
  await web.getByRole('radio', { name: 'Sim' }).check()
  await web.getByRole('button', { name: 'Igualar Nina' }).click()
  await web.getByRole('button', { name: 'Mudar 1' }).click()
  await expect(web).toHaveCount(0)
  await section('servidor')
  await programOptions(page)
  await press(page, 'Mudar horário e tipo de versão')
  const updates = page.getByRole('dialog', { name: 'Atualizações' })
  await updates.getByRole('radio', { name: /Só de madrugada/ }).check()
  await updates.getByRole('button', { name: 'Salvar' }).click()
  await expect(updates).toHaveCount(0)

  await page.reload()
  await expect(await programOptions(page)).toContainText('Só de madrugada, só as estáveis')
  await section('horario')
  await expect(card('Horário').getByRole('combobox', { name: 'Fuso' })).toHaveValue('Asia/Tokyo')
  await section('bots')
  await expect(card('Ritmo dos bots')).toContainText('2 de cada vez')
  await section('provedores')
  await expect(card('Padrão dos bots').getByRole('button', { name: 'Desfazer a última mudança' })).toBeVisible()

  await begin(page, 'tool plan_show {"plan":"Primeiro juntar as contas"}')
  await press(page, 'Autorizar')
  await expect(page.locator('article').last()).toContainText('ok:')
})
