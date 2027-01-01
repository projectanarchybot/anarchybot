import { expect, test, type Page } from '@playwright/test'
import { inMenu } from './conversationMenu'
import { faultless, problemsOf } from './problems'
import { dialog } from './regions'

const open = (page: Page, hash: string) => page.goto(`/?scene=prepared${hash}`)
const offer = (page: Page) => page.getByRole('region', { name: 'Você pediu preço de mercado 9 vezes' })
const instructions = (page: Page) => page.locator('textarea[aria-labelledby="instructions"]')

async function inBotMenu(page: Page, name: string) {
  await page.getByRole('button', { name: 'Mais', exact: true }).click()
  await page.getByRole('button', { name, exact: true }).click()
}

async function askedQuestions(page: Page) {
  await open(page, '#/agentes/novo')
  await page.getByRole('textbox', { name: 'Nome', exact: true }).fill('Nina')
  await page.getByRole('button', { name: 'Montar com perguntas' }).click()
  const job = page.getByRole('textbox', { name: 'O que Nina vai fazer?' })
  await job.fill('Cuidar da agenda')
  await job.press('Enter')
  await page.getByRole('button', { name: 'Da família' }).click()
  await expect(page.getByText('Quando aviso?')).toBeVisible()
}

async function tried(page: Page) {
  await open(page, '#/agentes/dora')
  await inBotMenu(page, 'Provar')
  const trials = dialog(page, 'Provar Dora')
  await trials.getByRole('textbox', { name: 'Pergunta 1' }).fill('Que horas busco as crianças?')
  await trials.getByRole('textbox', { name: 'O que esperar' }).fill('Às 17h')
  await trials.getByRole('button', { name: 'Executar', exact: true }).click()
  await expect(trials.getByText('Agora respondeu')).toBeVisible()
  return trials
}

async function studied(page: Page) {
  await open(page, '#/agentes/dora')
  await inBotMenu(page, 'Ler antes de começar')
  const study = dialog(page, 'O que Dora deve ler')
  await study.getByRole('textbox', { name: 'Páginas, uma por linha' }).fill('exemplo.com/escola')
  await study.getByRole('button', { name: 'Ler', exact: true }).click()
  await expect(study.getByText('O que foi aprendido')).toBeVisible()
}

async function usersOfSkill(page: Page) {
  await open(page, '#/skills/tela')
  await page.getByRole('button', { name: 'Quem usa' }).click()
  const users = dialog(page, 'Tela nova')
  await expect(users.getByRole('checkbox', { name: /Todos, e os que vierem/ })).toBeVisible()
  return users
}

async function groupFacts(page: Page) {
  await open(page, '#/conversa/casa')
  await inMenu(page, 'Tom do grupo')
  const group = dialog(page, 'No tom deste grupo')
  await group.getByText('A feira é no sábado de manhã').scrollIntoViewIfNeeded()
  return group
}

test('a new bot asks, one question at a time, and fills its page without being created', async ({ page }) => {
  await askedQuestions(page)
  await page.getByRole('button', { name: 'Pular' }).click()
  await page.getByRole('button', { name: 'Começar' }).click()
  await expect(instructions(page)).toHaveValue('Cuidar da agenda\nDe quem é a agenda? Da família')
  await expect(page).toHaveURL(/agentes\/novo/)
})

test('the files to study are chosen by a button of ours, and one may be taken out', async ({ page }) => {
  await page.setViewportSize({ width: 390, height: 844 })
  await open(page, '#/agentes/dora')
  await inBotMenu(page, 'Ler antes de começar')
  const study = dialog(page, 'O que Dora deve ler')
  await expect(study.locator('input[type=file]')).toBeHidden()

  const long = `combinados-${'da-escola-'.repeat(8)}.txt`
  const chooser = page.waitForEvent('filechooser')
  await study.getByRole('button', { name: /^Escolher arquivo/ }).press('Enter')
  const asked = await chooser
  expect(asked.isMultiple()).toBe(true)
  await asked.setFiles([
    { name: long, mimeType: 'text/plain', buffer: Buffer.from('A escola fecha às 17h30.') },
    { name: 'recado.md', mimeType: 'text/markdown', buffer: Buffer.from('Reunião na segunda.') },
  ])
  await expect(study.getByRole('listitem')).toHaveCount(2)
  expect(await study.getByText(long).evaluate((shown) => shown.scrollWidth > shown.clientWidth)).toBe(true)
  expect(await study.evaluate((window) => window.scrollWidth <= window.clientWidth)).toBe(true)

  await study.getByRole('button', { name: 'Remover recado.md' }).click()
  await expect(study.getByRole('listitem')).toHaveCount(1)
  await study.getByRole('button', { name: 'Ler', exact: true }).click()
  await expect(study.getByText('O que foi aprendido')).toBeVisible()
})

test('a trial keeps the round before to compare', async ({ page }) => {
  const trials = await tried(page)
  await expect(trials).toContainText('A última execução custou')
  await trials.getByRole('button', { name: 'Executar', exact: true }).click()
  await expect(trials.getByText('Antes respondia')).toBeVisible()
})

test('who takes care of a bot is chosen and kept', async ({ page }) => {
  await open(page, '#/agentes/dora')
  await inBotMenu(page, 'Quem cuida')
  const carer = dialog(page, 'Quem cuida')
  await carer.getByRole('combobox', { name: 'Quem cuida' }).selectOption({ label: 'Bia' })
  await carer.getByRole('button', { name: 'Salvar' }).click()
  await expect(carer).toHaveCount(0)
  await inBotMenu(page, 'Quem cuida')
  await expect(carer.getByRole('combobox', { name: 'Quem cuida' })).toHaveValue('bia')
})

test('a skill given to everyone leaves nothing to choose', async ({ page }) => {
  const users = await usersOfSkill(page)
  await users.getByRole('checkbox', { name: /Todos, e os que vierem/ }).check()
  await expect(users.getByRole('checkbox', { name: /^Nina/ })).toBeDisabled()
  await users.getByRole('button', { name: 'Salvar' }).click()
  await expect(users).toHaveCount(0)
})

test('the bot offered opens the new one already knowing what it is for', async ({ page }) => {
  await open(page, '#/conversa/whatsapp')
  await offer(page).getByRole('button', { name: 'Criar esse bot' }).click()
  await expect(page).toHaveURL(/agentes\/novo/)
  await expect(page.getByText('preço de mercado', { exact: true })).toBeVisible()
  await expect(page.getByText('De quem é a agenda?')).toBeVisible()
})

test('an offer refused goes away and stays away', async ({ page }) => {
  await open(page, '#/conversa/whatsapp')
  await offer(page).getByRole('button', { name: 'Agora não' }).click()
  await expect(offer(page)).toHaveCount(0)
  await page.goto('/?scene=prepared#/conversa/dependencias')
  await expect(page.getByRole('main')).toBeVisible()
  await expect(offer(page)).toHaveCount(0)
})

test('a memory changed by another waits for who wrote it', async ({ page }) => {
  await open(page, '#/sobre')
  await expect(page.getByText('“Reunião da escola às 9” virou “Reunião da escola às 10”')).toBeVisible()
  await page.getByRole('button', { name: 'Aceitar' }).click()
  await expect(page.getByRole('heading', { name: 'Bia mudou uma lembrança' })).toHaveCount(0)
})

test('what the group knows is added, changed and removed without closing the group', async ({ page }) => {
  const group = await groupFacts(page)
  await group.getByRole('button', { name: 'Adicionar', exact: true }).click()
  const fact = group.getByRole('textbox', { name: 'O que o grupo deve saber' })
  await fact.fill('O lixo passa na terça')
  await fact.press('Enter')
  await expect(group.getByText('O lixo passa na terça')).toBeVisible()
  await group.getByRole('button', { name: 'Mais: O lixo passa na terça' }).click()
  await group.getByRole('button', { name: 'Remover', exact: true }).click()
  await expect(group.getByText('O lixo passa na terça')).toHaveCount(0)
  await expect(group).toBeVisible()
})

const SCREENS: Record<string, (page: Page) => Promise<unknown>> = {
  f496: askedQuestions,
  f422: tried,
  f497: studied,
  f498: usersOfSkill,
  f500: async (page) => {
    await open(page, '#/conversa/whatsapp')
    await expect(offer(page)).toBeVisible()
  },
  f501: async (page) => {
    await open(page, '#/agentes/dora')
    await inBotMenu(page, 'Quem cuida')
    await expect(dialog(page, 'Quem cuida')).toBeVisible()
  },
  f502: async (page) => {
    await open(page, '#/sobre')
    await expect(page.getByRole('heading', { name: 'Bia mudou uma lembrança' })).toBeVisible()
  },
  f503: groupFacts,
}

for (const [theme, said] of [['light', 'claro'], ['dark', 'escuro']] as const) {
  for (const [width, height, where] of [[1440, 900, ''], [390, 844, 'celular-']] as const) {
    for (const [name, show] of Object.entries(SCREENS)) {
      test(`${name} ${where}${said}`, async ({ page }) => {
        const problems = problemsOf(page)
        await page.emulateMedia({ colorScheme: theme, reducedMotion: 'reduce' })
        await page.setViewportSize({ width, height })
        await show(page)
        await page.screenshot({ path: `shots/${name}-${where}${said}.png`, animations: 'disabled' })
        await faultless(page, problems)
      })
    }
  }
}
