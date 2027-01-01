import { expect, test, type Page } from '@playwright/test'
import { WINDOW_CODE } from './preparing'
import { card, dialog } from './regions'


async function openSettings(page: Page) {
  await page.goto('/?scene=still#/configuracoes')
  await expect(card(page, 'O programa')).toBeVisible()
}

test('the program says its version, is looked for and restarts once the bots end', async ({ page }) => {
  await openSettings(page)
  const program = card(page, 'O programa')
  await expect(program).toContainText('Em dia')
  await expect(program).toContainText('Versão 1.4')
  await expect(program).toContainText('Procurada hoje, 6:00')

  await program.getByRole('switch', { name: 'Atualizar sozinho' }).uncheck()
  await expect(program.getByRole('switch', { name: 'Atualizar sozinho' })).not.toBeChecked()
  await program.getByRole('button', { name: 'Procurar' }).click()
  await expect(program).not.toContainText('Procurada hoje, 6:00')

  await program.getByRole('button', { name: 'Reiniciar' }).click()
  const asked = dialog(page, 'Reiniciar agora?')
  await expect(asked).toContainText('Tobias está trabalhando em “conferindo os preços”')
  await asked.getByRole('button', { name: 'Esperar' }).click()
  await expect(asked).toHaveCount(0)
  await expect(program).toContainText('Esperando os bots terminarem')
})

test('what runs behind is shown with its bot and stopped', async ({ page }) => {
  await openSettings(page)
  const running = card(page, 'Rodando por trás')
  await expect(running).toContainText('Tobias, há 2 h')
  await expect(running).toContainText('Dora, há 4 min')

  await running.getByRole('button', { name: 'Parar Servidor da planilha' }).click()

  await expect(running).not.toContainText('Servidor da planilha')
  await expect(running).toContainText('Baixando as receitas')
})

test('the pace of the bots and the time zone are picked', async ({ page }) => {
  await openSettings(page)
  const pace = card(page, 'Ritmo dos bots')
  await expect(pace).toContainText('Automático, 4 neste computador')

  await pace.getByRole('button', { name: 'Mudar quantos ao mesmo tempo' }).click()
  const form = dialog(page, 'Quantos ao mesmo tempo')
  await form.getByRole('radio', { name: '2' }).check()
  await form.getByRole('button', { name: 'Salvar' }).click()
  await expect(pace).toContainText('2 de cada vez')

  const plan = pace.getByRole('switch', { name: 'Plano antes do trabalho longo' })
  await plan.uncheck()
  await expect(plan).not.toBeChecked()

  const zone = card(page, 'Horário').getByRole('combobox', { name: 'Fuso' })
  await zone.selectOption('Asia/Tokyo')
  await expect(zone).toHaveValue('Asia/Tokyo')
})

test('doing the simplest requests without a bot is turned off and on', async ({ page }) => {
  await openSettings(page)
  const simple = card(page, 'Ritmo dos bots').getByRole('switch', { name: 'Pedidos simples na hora' })
  await expect(simple).toBeChecked()

  await simple.uncheck()
  await expect(simple).not.toBeChecked()

  await simple.check()
  await expect(simple).toBeChecked()
})

test('a default is changed for the followers, who has its own way is matched, and it is undone', async ({ page }) => {
  await openSettings(page)
  await page.getByRole('switch', { name: 'Modo avançado' }).check()
  const defaults = card(page, 'Padrão dos bots')
  await expect(defaults).toContainText('Seguido por 9 de 11')
  await expect(defaults).toContainText('Seguido por 11 de 11')
  await expect(defaults).toContainText('Seguido por 6 de 11')

  await defaults.getByRole('button', { name: 'Ver: Mexer em arquivos' }).click()
  const form = dialog(page, 'Mexer em arquivos')
  await expect(form).toContainText('6 bots mudam agora.')
  await form.getByRole('button', { name: 'Igualar Ivo' }).click()
  await form.getByRole('button', { name: 'Mudar 7' }).click()

  await expect(defaults).toContainText('Seguido por 10 de 11')
  await defaults.getByRole('button', { name: 'Desfazer a última mudança' }).click()
  await expect(defaults).toContainText('Seguido por 6 de 11')
})

test('the usage map is turned off and on, and shows word for word what goes', async ({ page }) => {
  await openSettings(page)
  const program = card(page, 'O programa')
  const map = program.getByRole('switch', { name: 'Aparecer no mapa de uso' })
  await expect(map).toBeChecked()
  await expect(program).toContainText('Último aviso hoje, 9:12')
  const name = program.getByText('Aparecer no mapa de uso', { exact: true })
  expect(await name.evaluate((element) => element.scrollWidth - element.clientWidth), 'the name is whole').toBeLessThanOrEqual(0)

  const see = program.getByRole('button', { name: /^Ver o que vai/ })
  await see.focus()
  await page.keyboard.press('Enter')
  const told = dialog(page, 'O que este servidor avisa')
  await expect(told.locator('dt')).toHaveText(['Versão', 'Sistema', 'Primeira vez hoje', 'Primeira vez na semana', 'Primeira vez no mês', 'Primeira vez de todas'])
  await expect(told.locator('dd')).toHaveText(['1.4.1', 'Linux', 'Sim', 'Não', 'Não', 'Não'])
  await expect(told.getByRole('list', { name: 'O que nunca vai' }).getByRole('listitem')).toHaveCount(5)
  await page.keyboard.press('Escape')
  await expect(told).toHaveCount(0)
  await expect(see).toBeFocused()

  await map.focus()
  await page.keyboard.press('Space')
  await expect(map).not.toBeChecked()
  await expect(program).toContainText('Desligado, nada é enviado')
  await expect(see).toHaveCount(0)
  await page.keyboard.press('Space')
  await expect(map).toBeChecked()
  await see.click()
  await told.getByRole('button', { name: 'Fechar' }).last().click()
  await expect(told).toHaveCount(0)
})

test('starting with the computer is turned off, though the answer comes before the click is over', async ({ page }) => {
  await openSettings(page)
  const starts = card(page, 'O programa').getByRole('switch', { name: 'Começar junto com o computador' })
  await expect(starts).toBeChecked()

  await starts.click()
  await expect(starts).not.toBeChecked()
})

test('how it opens, and the icon by the clock, are chosen on the card of the program', async ({ page }) => {
  await openSettings(page)
  const program = card(page, 'O programa')
  await expect(program).toContainText('Janela própria')

  await program.getByRole('radio', { name: 'Navegador' }).check()
  await expect(program).toContainText('No navegador')

  const icon = program.getByRole('switch', { name: 'Ícone perto do relógio' })
  await expect(icon).toBeChecked()
  await icon.uncheck()
  await expect(icon).not.toBeChecked()
  await expect(program.getByRole('radio', { name: 'Navegador' })).toBeChecked()
})

for (const [address, title, said, leave] of [
  ['#/celular', 'Entrar no celular', 'entre com esta mesma conta', 'Entendi'],
  ['#/janela', 'Pode fechar quando quiser', 'não para os bots', 'Entendi'],
  ['#/parar', 'Parar tudo?', 'o trabalho fica pela metade', 'Cancelar'],
] as const) {
  test(`what the icon by the clock asks for opens over the page and closes: ${address}`, async ({ page }) => {
    await page.goto(`/?scene=still${address}`)
    const asked = dialog(page, title)
    await expect(asked).toContainText(said)

    await asked.getByRole('button', { name: leave }).last().click()
    await expect(asked).toHaveCount(0)
    await expect(page).not.toHaveURL(new RegExp(`${address}$`))
  })
}

test('the computer is kept awake with the code of the program, and let go without it', async ({ page }) => {
  await openSettings(page)
  const program = card(page, 'O programa')
  const kept = program.getByRole('switch', { name: 'Não deixar o computador dormir' })
  await expect(kept).not.toBeChecked()
  await expect(program).toContainText('Se ele dormir, ninguém entra de fora e as rotinas esperam')

  await kept.click()
  const asked = dialog(page, 'Não deixar o computador dormir?')
  await asked.getByRole('textbox', { name: 'Código da janela do programa' }).fill(WINDOW_CODE)
  await asked.getByRole('button', { name: 'Ligar', exact: true }).click()
  await expect(asked).toHaveCount(0)
  await expect(kept).toBeChecked()
  await expect(program).toContainText('Acordado agora. A tela ainda apaga sozinha')

  await kept.click()
  await expect(kept).not.toBeChecked()
})

for (const [state, said, checked] of [
  ['battery', 'Na bateria ele pode dormir. Volta a valer na tomada', true],
  ['refused', 'Este computador não deixou. Mude em Energia, nas configurações dele', false],
] as const) {
  test(`what keeps the computer awake is said as it is: ${state}`, async ({ page }) => {
    await page.goto(`/?scene=still&awake=${state}#/configuracoes`)
    const program = card(page, 'O programa')
    await expect(program).toContainText(said)
    await expect(program.getByRole('switch', { name: 'Não deixar o computador dormir' })).toBeChecked({ checked })
  })
}
