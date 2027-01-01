import { expect, test, type Page } from '@playwright/test'
import { opensWithSources } from './madeFile'
import { inList, pick } from './listed'
import { photographed } from './photos'

const name = (page: Page) => page.getByRole('textbox', { name: 'Nome da rotina' })
const task = (page: Page) => page.getByRole('textbox', { name: 'O que fazer' })
// The sidebar has conversations of the same names.
const save = (page: Page) => page.getByRole('button', { name: 'Salvar' }).click()

async function open(page: Page) {
  await page.goto('/?scene=still#/conversas')
  await page.getByRole('link', { name: 'Rotinas' }).click()
  await expect(page.getByRole('heading', { level: 1, name: 'Rotinas' })).toBeVisible()
}

test('a routine is made, changed, run and removed', async ({ page }) => {
  await open(page)
  await page.getByRole('link', { name: 'Nova rotina' }).click()
  await name(page).fill('Olhar os avisos')
  await task(page).fill('Leia os avisos do compilador.')
  await page.getByRole('checkbox', { name: 'sábado' }).check()
  await save(page)
  await expect(inList(page, 'Olhar os avisos')).toHaveAttribute('aria-current', 'page')
  await expect(inList(page, 'Olhar os avisos')).toContainText('9:00')

  await page.getByRole('radio', { name: 'Intervalo' }).check()
  await save(page)
  await expect(inList(page, 'Olhar os avisos')).toContainText('A cada 4 horas')

  await page.getByRole('button', { name: 'Executar agora' }).click()
  await expect(inList(page, 'Olhar os avisos')).toContainText('Trabalhando')

  await page.getByRole('button', { name: 'Apagar', exact: true }).click()
  await page.getByRole('dialog').getByRole('button', { name: 'Apagar Olhar os avisos' }).click()
  await expect(inList(page, 'Olhar os avisos')).toHaveCount(0)
})

test('a routine takes a model of its own, and gives it back', async ({ page }) => {
  await open(page)
  await pick(page, 'Conferir os testes da noite')
  const field = (chosen: string) => page.getByRole('button', { name: new RegExp(`^Modelo: ${chosen}`, 'i') })
  const choose = async (from: string, option: string) => {
    await field(from).click()
    await page.getByRole('dialog').getByRole('radio', { name: new RegExp(`^${option}`, 'i') }).click()
    // Picking closes the window.
    await expect(page.getByRole('dialog')).toHaveCount(0)
  }

  await choose('O mesmo do bot', 'Haiku')
  await save(page)
  await expect(field('Haiku')).toBeVisible()

  await choose('Haiku', 'O mesmo do bot')
  await save(page)
  await expect(field('O mesmo do bot')).toBeVisible()
})

test('a routine is turned off in the list', async ({ page }) => {
  await open(page)
  const on = page.getByRole('switch', { name: 'Ativar Conferir os testes da noite' })
  await expect(on).toBeChecked()
  await on.click()
  await expect(on).not.toBeChecked()
  await expect(inList(page, 'Conferir os testes da noite')).toContainText('Pausada')
})

test('the line of the day shows each bot at its hour, and an example fills a new routine', async ({ page }) => {
  await page.clock.setFixedTime(new Date('2026-12-22T09:41:00-03:00'))
  await page.goto('/?scene=hours#/rotinas')
  const day = page.getByRole('region', { name: 'O que cada bot faz hoje' })
  await expect(day.getByRole('listitem')).toContainText(['Lembrar o remédio', 'Resumo do e-mail', 'Contas que vencem', 'O que falta em casa', 'Resumo da noite'])
  await expect(day).not.toContainText('Promoções de voo')
  await expect(inList(page, 'Resumo do e-mail')).toContainText('Feita hoje')
  await expect(inList(page, 'Contas que vencem')).toContainText('Em 2 horas')

  await page.getByRole('button', { name: 'Usar Fechar o mês' }).click()
  await expect(name(page)).toHaveValue('Fechar o mês')
  // An example chooses no bot: the person does.
  const who = page.getByRole('combobox', { name: 'Quem faz' })
  await expect(who).toHaveValue('')
  await expect(page.getByRole('button', { name: 'Salvar' })).toBeDisabled()
  await who.selectOption({ index: 1 })
  await save(page)
  await expect(inList(page, 'Fechar o mês')).toContainText('Último dia do mês, 18:00')
})

test('a new address is shown once, after the person agrees', async ({ page }) => {
  await open(page)
  await pick(page, 'Erro novo no site')
  await expect(page.getByText('Só este computador alcança o endereço')).toBeVisible()
  await page.getByRole('button', { name: 'Criar novo endereço' }).click()
  await page.getByRole('dialog').getByRole('button', { name: 'Criar novo endereço' }).click()
  await expect(page.getByText('Copie agora')).toBeVisible()
  await expect(page.getByText(/\/call\/site/)).toBeVisible()
  await expect(page.getByRole('button', { name: 'Copiar o endereço' })).toHaveCount(1)
  await expect(page.getByRole('button', { name: 'Copiar a chave' })).toHaveCount(1)
  await expect(page.getByRole('main')).not.toContainText('curl')

  await pick(page, 'Resumo do mês')
  await pick(page, 'Erro novo no site')
  await expect(page.getByText('Copie agora')).toHaveCount(0)
})

test('what was not saved is only lost when the person says so', async ({ page }) => {
  await open(page)
  await pick(page, 'Conferir os testes da noite')
  await task(page).fill('Outra coisa')
  await inList(page, 'Atualizar dependências').click()
  const question = page.getByRole('dialog', { name: 'Descartar as mudanças?' })
  await question.getByRole('button', { name: 'Continuar editando' }).click()
  await expect(task(page)).toHaveValue('Outra coisa')
})

test('on a phone a routine opens on a screen of its own', async ({ page }) => {
  await page.setViewportSize({ width: 390, height: 844 })
  await page.goto('/?scene=still#/conversas')
  await page.getByRole('link', { name: 'Apps' }).click()
  await page.getByRole('main').getByRole('link', { name: 'Rotinas' }).click()
  await pick(page, 'Conferir os testes da noite')
  await expect(name(page)).toHaveValue('Conferir os testes da noite')
  await expect(page.getByRole('heading', { level: 1, name: 'Rotinas' })).toHaveCount(0)
  await page.getByRole('link', { name: 'Voltar' }).click()
  await expect(page.getByRole('heading', { level: 1, name: 'Rotinas' })).toBeVisible()
})

const kept = (page: Page) => page.getByRole('region', { name: 'Monitoramento' })

test('what is watched has its own card, is turned off there and a new one is made', async ({ page }) => {
  await page.goto('/?scene=watch#/rotinas')
  await expect(kept(page).getByRole('listitem')).toContainText(['R$ 612 hoje. Avisa abaixo de R$ 550', 'Até três por dia', 'Página da escola. Nada mudou'])

  await page.getByRole('switch', { name: 'Ativar Notícias de jardinagem' }).click()
  await expect(page.getByRole('switch', { name: 'Ativar Notícias de jardinagem' })).not.toBeChecked()

  await page.getByRole('button', { name: 'Monitorar algo' }).click()
  await name(page).fill('Geladeira')
  await task(page).fill('Me avise do preço.')
  await page.getByRole('textbox', { name: 'Endereço da página' }).fill('loja.example/geladeira')
  await page.getByRole('spinbutton', { name: 'Avisar só abaixo de (opcional)' }).fill('2500')
  await save(page)
  await expect(kept(page).getByRole('listitem').filter({ hasText: 'Geladeira' })).toContainText('Ainda não verificada. Avisa abaixo de R$ 2.500')
  await expect(inList(page, 'Geladeira')).toHaveCount(1)
})

test('news of a watch is told in the conversation, where the watching can be stopped', async ({ page }) => {
  await page.goto('/?scene=watch#/conversa/viagem')
  await expect(page.getByText('A passagem caiu para R$ 534')).toBeVisible()
  await expect(page.getByRole('link', { name: 'Ver a página' })).toHaveAttribute('href', 'https://passagens.example/recife')

  await page.getByRole('button', { name: 'Parar de monitorar' }).click()
  await expect(page.getByRole('button', { name: 'Monitoramento encerrado' })).toBeVisible()
  await page.getByRole('link', { name: 'Rotinas' }).click()
  await expect(page.getByRole('switch', { name: 'Ativar Passagem para Recife' })).not.toBeChecked()
})

test('a file a bot made is opened under its answer, with where it came from', async ({ page }) => {
  await page.route('**/files/pousadas', (route) => route.fulfill({ contentType: 'text/csv', body: '"Pousada","Preço"\n"Pousada do Sol","R$ 370"\n' }))
  await page.goto('/?scene=watch#/conversa/viagem')

  await opensWithSources(page, 'De onde veio: 4 sites', 'Guia de Boa Viagem', 'https://exemplo.example/2')
})

test('what a routine learned is told once and undone with one touch', async ({ page }) => {
  await page.goto('/?scene=learned#/conversa/passagem')
  const notice = page.getByRole('region', { name: 'Executa sem custo' })
  await notice.getByRole('button', { name: 'Entendido' }).click()
  await expect(notice).toHaveCount(0)

  await page.getByRole('link', { name: 'Rotinas' }).click()
  await expect(inList(page, 'Preço da passagem')).toContainText('Sem custo')
  await pick(page, 'Preço da passagem')
  await page.getByRole('button', { name: 'Voltar a fazer com Rui' }).click()
  await expect(page.getByRole('region', { name: 'Executa sem custo' })).toHaveCount(0)
  await expect(inList(page, 'Preço da passagem')).not.toContainText('Sem custo')
})

/** A routine every so long, held to some hours and of one bot more, with what it was asked at the end of the form. */
async function hours(page: Page) {
  // A phone has no sidebar to go by.
  await page.goto('/?scene=still#/rotinas')
  await pick(page, 'Conferir os testes da noite')
  await page.getByRole('radio', { name: 'Intervalo' }).check()
  await page.getByRole('switch', { name: 'Só em alguns horários' }).check()
  await page.getByRole('switch', { name: /Outros bots também/ }).check()
  await page.getByRole('group', { name: 'Quais também fazem' }).getByRole('switch', { name: /Tobias/ }).check()
  await page.getByRole('switch', { name: /Só falar quando houver novidade/ }).check()
  await page.getByRole('switch', { name: /Informar só o que mudou/ }).check()
  await page.getByRole('combobox', { name: 'Se o servidor estiver desligado' }).selectOption('always')
  await page.getByRole('combobox', { name: 'Máximo por dia' }).selectOption('3')
}

test('a routine keeps to hours, is of several bots and is duplicated, the copy off', async ({ page }) => {
  await hours(page)
  await save(page)
  await expect(page.getByLabel('Das', { exact: true })).toHaveValue('08:00')

  await page.getByRole('button', { name: /^(Opções de|Mais sobre) Conferir os testes da noite$/ }).click()
  await page.getByRole('button', { name: 'Duplicar' }).click()
  await expect(name(page)).toHaveValue('Conferir os testes da noite (cópia)')
  await save(page)
  await expect(page.getByRole('switch', { name: 'Ativar Conferir os testes da noite (cópia)' })).not.toBeChecked()
})

photographed('the hours and the bots of a routine', 'routine-hours', async (page) => {
  await hours(page)
  await page.getByRole('switch', { name: 'Só em alguns horários' }).scrollIntoViewIfNeeded()
})

photographed('what else a routine is asked', 'routine-asked', async (page) => {
  await hours(page)
  await page.getByRole('combobox', { name: 'Máximo por dia' }).scrollIntoViewIfNeeded()
})
