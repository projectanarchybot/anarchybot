/** Each moment where a screen asked for a command before, as it is now: a button, or nothing to do. */

import { expect, type Page } from '@playwright/test'
import { photographed } from './photos'
import { card, dialog } from './regions'

const first = (has: string) => async (page: Page) => page.goto(`/?scene=first&has=${has}`)
const signIn = (page: Page) => page.getByRole('button', { name: 'Entrar no Claude' }).click()

photographed('the first screen before signing in', 'sc-primeira-antes', async (page) => {
  await first('notool')(page)
  await expect(page.getByRole('button', { name: 'Entrar no Claude' })).toBeEnabled()
})

photographed('the program installing on the first screen', 'sc-primeira-instalando', async (page) => {
  await first('notool')(page)
  await signIn(page)
  await expect(page.getByRole('progressbar', { name: 'Instalando o Claude Code' })).toBeVisible()
})

photographed('an installation that failed on the first screen', 'sc-primeira-falhou', async (page) => {
  await first('nodownload')(page)
  await signIn(page)
  await expect(page.getByRole('button', { name: 'Tentar de novo: Claude' })).toBeEnabled()
})

photographed('the first screen once signed in', 'sc-primeira-ligado', async (page) => {
  await first('notool')(page)
  await signIn(page)
  await expect(page.getByText('Conectado com a sua conta').first()).toBeVisible()
})

photographed('the card of the accounts', 'sc-cartao-conta', async (page) => {
  await page.goto('/?scene=signin#/configuracoes/modelos')
  await expect(card(page, 'Contas')).toContainText('Falta entrar')
})

photographed('signing in to another tool on its page', 'sc-ferramenta-entrar', async (page) => {
  await page.goto('/?scene=still#/configuracoes')
  await card(page, 'Outras ferramentas').getByRole('button', { name: 'Pôr outra ferramenta' }).click()
  await dialog(page, 'Pôr outra ferramenta').getByRole('button', { name: 'Instalar' }).first().click()
  await dialog(page, 'Instalar o Kimi Code?').getByRole('button', { name: 'Instalar' }).click()
  await dialog(page, 'Instalando o Kimi Code').getByRole('button', { name: 'Entrar' }).click()
  await expect(dialog(page, 'Entrar no Kimi Code')).toContainText('WXYZ-9K2Q')
})

photographed('restoring a copy', 'sc-restaurar', async (page) => {
  await page.goto('/?scene=still#/configuracoes/backup')
  await card(page, 'Backup').getByRole('button', { name: 'Restaurar' }).click()
  await expect(dialog(page, 'Voltar a uma cópia')).toBeVisible()
})

photographed('confirming by the account who it is', 'sc-sou-eu', async (page) => {
  await page.goto('/?scene=still&places=linked#/configuracoes')
  await card(page, 'O programa').getByRole('switch', { name: 'Não deixar o computador dormir' }).click()
  await expect(dialog(page, 'Não deixar o computador dormir?')).toBeVisible()
})

for (const [name, opened] of [
  ['onepassword', /^1Password/],
  ['bitwarden', /^Bitwarden/],
  ['protonpass', /^Proton Pass/],
] as const)
  photographed(`the vault of ${name}`, `sc-cofre-${name}`, async (page) => {
    await page.goto('/?scene=store#/prontos/servicos')
    await page.getByRole('button', { name: opened }).click()
    await expect(page.getByRole('dialog')).toContainText('Falta o cadastro')
  })
