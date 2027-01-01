import AxeBuilder from '@axe-core/playwright'
import { expect, test, type Page } from '@playwright/test'
import { atCareHour } from './drawingDay'
import { problemsOf } from './problems'
import { card, dialog } from './regions'

test.use({ permissions: ['clipboard-read', 'clipboard-write'] })

async function open(page: Page, path = '') {
  await atCareHour(page)
  await page.goto(`/?scene=still#/configuracoes${path}`)
  await expect(page.getByRole('heading', { level: 1 })).toBeVisible()
}

/** No fault that a machine can find in what is on the screen. */
const clean = async (page: Page) => expect((await new AxeBuilder({ page }).analyze()).violations).toEqual([])

test('what fills the disk is shown, and what can be made again is cleaned', async ({ page }) => {
  const problems = problemsOf(page)
  await open(page)
  const space = card(page, 'Espaço')
  await expect(space).toContainText('38 de 120 GB')
  await expect(space).toContainText('Só é removido o que pode ser recriado.')
  await expect(space.getByRole('listitem').filter({ hasText: /^Ivo/ })).toContainText('12 GB')
  await space.getByRole('button', { name: 'Liberar 3 GB' }).click()
  await expect(space.getByRole('button', { name: /^Limpar/ })).toHaveCount(0)
  await expect(space).toContainText('35 de 120 GB')
  expect(problems).toEqual([])
})

test('a moment is picked from a point with a name, or typed, and gone back to', async ({ page }) => {
  await open(page)
  await card(page, 'Backup').getByRole('button', { name: 'Restaurar no tempo' }).click()
  const asked = dialog(page, 'Restaurar até quando?')
  await expect(asked).toContainText('Antes de apagar “Viagem”')
  await expect(asked).toContainText('Hoje, 14:31')
  await asked.getByRole('button', { name: 'Usar' }).click()
  await expect(asked.getByLabel('hora')).toHaveValue('14:31')
  await clean(page)
  await asked.getByLabel('dia').fill('2000-01-01')
  await asked.getByRole('button', { name: 'Restaurar', exact: true }).click()
  await expect(asked.getByRole('alert')).toContainText('É possível restaurar até')
  await asked.getByRole('button', { name: 'Usar' }).click()
  await asked.getByRole('button', { name: 'Restaurar', exact: true }).click()
  await expect(asked.getByRole('status')).toContainText('O programa será reiniciado')
})

test('the tools say their versions, and why one stayed', async ({ page }) => {
  await open(page)
  const tools = card(page, 'Ferramentas em dia')
  await expect(tools).toContainText('Claude Code 2.1')
  await expect(tools).toContainText('Atualizado hoje, 3:10, sem interromper nada')
  await expect(tools).toContainText('Codex 0.148')
  await tools.getByRole('button', { name: 'Ver' }).click()
  const why = dialog(page, 'Codex 0.148')
  await expect(why).toContainText('A versão 0.149.0 falhou no teste')
  await why.getByRole('button', { name: 'Fechar' }).click()
  await tools.getByRole('switch', { name: 'Ferramentas em dia' }).uncheck()
  await expect(tools.getByText('Atualizado', { exact: true })).toHaveCount(0)
})

test('a check says what is in order, and a repair is shown before it is done', async ({ page }) => {
  await open(page)
  const checkup = card(page, 'Tudo certo?')
  await expect(checkup).toContainText('11 coisas em ordem')
  await expect(checkup).toContainText('O backup não é executado há 3 dias')
  await checkup.getByRole('button', { name: 'Consertar' }).click()
  const shown = dialog(page, 'Consertar')
  await expect(shown).toContainText('Fazer um backup completo agora.')
  await clean(page)
  await shown.getByRole('button', { name: 'Consertar' }).click()
  await expect(checkup).toContainText('12 coisas em ordem')
  await expect(checkup).not.toContainText('O backup não é executado')
  await checkup.getByRole('button', { name: 'Verificar' }).click()
  await expect(checkup).toContainText('12 coisas em ordem')
})

test('how the server is stands with the check, and what tells of it is turned on there', async ({ page }) => {
  await open(page)
  const checkup = card(page, 'Tudo certo?')
  await expect(checkup).toContainText('82 GB de 120 GB')
  await expect(checkup).toContainText('de hoje, 7:40 até hoje, 8:05')
  await checkup.getByRole('button', { name: 'Mudar o aviso de quando ficar fora' }).click()
  const asked = dialog(page, 'Avisar quando ficar fora')
  await asked.getByRole('textbox', { name: 'Endereço que espera um sinal' }).fill('https://vigia.example.com/casa')
  await clean(page)
  await asked.getByRole('button', { name: 'Salvar' }).click()
  await expect(checkup).toContainText('https://vigia.example.com/casa')
  await checkup.getByRole('switch', { name: 'Números para programas' }).check()
  const made = dialog(page, 'Números para programas')
  await expect(made).toContainText('/figures')
  await clean(page)
  await made.getByRole('button', { name: 'Fechar' }).last().click()
  await expect(checkup.getByRole('switch', { name: 'Números para programas' })).toBeChecked()
})

test('another program gets a key, is told what it asked and loses the access', async ({ page }) => {
  // Three looks at the accessibility of the largest page there is take a busy machine near the limit.
  test.slow()
  await open(page)
  const apps = card(page, 'Outros apps')
  await expect(apps).toContainText('Só Ivo, até 30 de janeiro')
  await expect(apps).toContainText('Só Dora, sem data para acabar')
  await apps.getByRole('button', { name: /^Editor do trabalho/ }).click()
  const asked = dialog(page, 'Editor do trabalho')
  await expect(asked).toContainText('Resumir as notas da reunião')
  await expect(asked).toContainText('Ivo, 40 segundos')
  await expect(asked).toContainText('Recusado: este app não pode')
  await expect(asked).toContainText('Ivo, 1 minuto')
  await clean(page)
  await asked.getByRole('button', { name: 'Fechar' }).click()

  await apps.getByRole('button', { name: 'Dar acesso a um app' }).click()
  const giving = dialog(page, 'Dar acesso a um app')
  await giving.getByRole('textbox', { name: 'Nome' }).fill('Meu editor')
  await giving.getByRole('switch', { name: /^Ivo/ }).check()
  await clean(page)
  await giving.getByRole('button', { name: 'Criar chave' }).click()
  const made = dialog(page, 'Meu editor')
  await expect(made).toContainText('a chave não aparece de novo')
  await made.getByRole('button', { name: 'Copiar a chave' }).click()
  expect(await page.evaluate(() => navigator.clipboard.readText())).toMatch(/^anb-/)
  await made.getByRole('button', { name: 'Fechar' }).click()
  await expect(apps).toContainText('Meu editor')

  await apps.getByRole('button', { name: /^Editor do trabalho/ }).click()
  await asked.getByRole('button', { name: 'Remover o acesso' }).click()
  const sure = dialog(page, 'Remover o acesso de Editor do trabalho?')
  await sure.getByRole('button', { name: 'Remover o acesso' }).click()
  await expect(apps).not.toContainText('Editor do trabalho')
})

test('the way to the server comes up with its delay and falls', async ({ page }) => {
  await open(page)
  const link = card(page, 'Ligação com o servidor')
  await expect(link).toContainText('Boa')
  await expect(link).toContainText('38 ms')
  await expect(link).toContainText('1, às 10:12')
})

test('a linked app says how much it was used, and takes a limit for the month', async ({ page }) => {
  await open(page, '/conectores')
  await card(page, 'Adicionados por você')
    .getByRole('button', { name: /^GitHub/ })
    .click()
  const connector = dialog(page, 'Conector')
  await expect(connector).toContainText('Usado 42 vezes neste mês')
  const limit = connector.getByRole('spinbutton', { name: 'Limite por mês (opcional)' })
  await limit.fill('500')
  await limit.press('Tab')
  await expect(limit).toHaveValue('500')
  await clean(page)
})
