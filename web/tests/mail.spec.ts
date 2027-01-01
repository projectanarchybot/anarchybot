import { expect, test, type Page } from '@playwright/test'
import { atDrawingHour } from './drawingDay'

const press = (page: Page, name: string) => page.getByRole('button', { name, exact: true }).click()
const row = (page: Page, name: string) => page.getByRole('link', { name, exact: true })
const written = (page: Page) => page.getByRole('textbox', { name: 'Texto', exact: true })
const confirm = (page: Page, name: string) => page.getByRole('dialog').getByRole('button', { name, exact: true }).click()

async function open(page: Page) {
  await atDrawingHour(page)
  await page.goto('/?scene=life#/email')
  await expect(page.getByText('Ivo escreveu no seu estilo')).toBeVisible()
}

test('a reply ready is read, changed and sent', async ({ page }) => {
  await open(page)
  await expect(written(page)).toHaveValue(/Confirmo a presença do Théo/)
  await written(page).fill('Vamos, sim.')
  await press(page, 'Enviar')
  await expect(page.getByText('Abra uma mensagem para ler.')).toBeVisible()
  await expect(page.getByText('Resposta pronta, falta você')).toBeVisible()
  await row(page, 'Carla Mendes').click()
  await expect(written(page)).toHaveValue(/Levamos a sobremesa/)
})

test('a bot writes the reply again, shorter', async ({ page }) => {
  await open(page)
  await press(page, 'Mais curta')
  await expect(written(page)).toHaveValue('Confirmo a presença do Théo no passeio de quinta. Obrigada, Marina')
})

test('what had no answer is chased with a draft', async ({ page }) => {
  await open(page)
  await press(page, 'Cobrar')
  await expect(written(page)).toHaveValue('Olá. Conseguiu ver a minha mensagem?')
  await expect(page.getByText('Para oficina@exemplo.com')).toBeVisible()
})

test('a message is put away and brought back', async ({ page }) => {
  await open(page)
  await row(page, 'Correios').click()
  await press(page, 'Arquivar ou mover')
  await press(page, 'Arquivar')
  await expect(page.getByText('Arquivado.')).toBeVisible()
  await expect(row(page, 'Correios')).toHaveCount(0)
  await press(page, 'Desfazer')
  await expect(row(page, 'Correios')).toBeVisible()
})

test('newsletters are left only after a yes', async ({ page }) => {
  await open(page)
  await press(page, 'Sair deles')
  await confirm(page, 'Sair')
  await expect(page.getByText('boletins que você nunca abriu')).toHaveCount(0)
})

test('the list is narrowed by account and by words', async ({ page }) => {
  await open(page)
  await press(page, 'Trabalho')
  await expect(row(page, 'Banco')).toBeVisible()
  await expect(row(page, 'Correios')).toHaveCount(0)
  await press(page, 'Todas')
  // The menu has a search of its own, of everything.
  await page.getByRole('main').getByRole('button', { name: 'Buscar', exact: true }).click()
  await page.getByRole('searchbox', { name: 'Buscar na lista' }).fill('fatura')
  await expect(row(page, 'Banco')).toBeVisible()
  await expect(row(page, 'Correios')).toHaveCount(0)
})

test('a new message is written and sent', async ({ page }) => {
  await open(page)
  await press(page, 'Escrever')
  const form = page.getByRole('dialog', { name: 'Escrever' })
  await form.getByLabel('Para', { exact: true }).fill('rita@exemplo.com')
  await form.getByLabel('Assunto', { exact: true }).fill('Domingo')
  await form.getByLabel('Texto', { exact: true }).fill('Te espero ao meio-dia.')
  await form.getByRole('button', { name: 'Enviar' }).click()
  await expect(form).toHaveCount(0)
})

test('e-mail is linked from the app, and a wrong password is said', async ({ page }) => {
  await atDrawingHour(page)
  await page.goto('/?scene=day#/email')
  await page.getByLabel('Seu e-mail').fill('marina@exemplo.com')
  await page.getByLabel('Senha de aplicativo').fill('errada')
  await press(page, 'Conectar')
  await expect(page.getByRole('alert')).toContainText('Não foi possível conectar')
  await page.getByLabel('Senha de aplicativo').fill('senha-do-app')
  await press(page, 'Conectar')
  await expect(row(page, 'Correios')).toBeVisible()
})

test('on a phone a message has a page of its own', async ({ page }) => {
  await page.setViewportSize({ width: 390, height: 844 })
  await atDrawingHour(page)
  await page.goto('/?scene=life#/email')
  await row(page, 'Escola Girassol').click()
  await expect(page.getByRole('heading', { name: 'Confirmação do passeio' })).toBeVisible()
  await page.getByRole('link', { name: 'Voltar' }).click()
  await expect(row(page, 'Correios')).toBeVisible()
})

/** The servers of e-mail are not in the demonstration: what they would answer is given here. */
const DOT = Buffer.from('iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAYAAAAfFcSJAAAADUlEQVR42mNk+M9QDwADhgGAWjR9awAAAABJRU5ErkJggg==', 'base64')

async function answering(page: Page) {
  await page.route('**/mail-files?*', (route) => route.fulfill({ contentType: 'image/png', body: DOT }))
  await page.route('**/mail-original?*', (route) =>
    route.fulfill({
      contentType: 'text/html; charset=utf-8',
      body: '<body style="background:#fff;font:14px sans-serif"><h2>Passeio ao jardim botânico</h2><p>Bom dia, famílias.</p></body>',
    }),
  )
}

const original = (page: Page) => page.locator('iframe[title="O e-mail como foi feito"]')

test('a file that came is seen inside and kept', async ({ page }) => {
  await answering(page)
  await open(page)
  await expect(page.getByText('PDF, 180 KB')).toBeVisible()
  await expect(page.getByRole('link', { name: 'Abrir' })).toHaveAttribute('download', 'autorizacao.pdf')
  await press(page, 'Abrir')
  await expect(page.getByRole('dialog').getByRole('img', { name: 'mapa.jpg' })).toBeVisible()
  await confirm(page, 'Fechar')
  await press(page, 'Guardar autorizacao.pdf')
  await expect(page.getByText('Guardado em Arquivos.')).toBeVisible()
})

test('a message is seen as made, with outside pictures only on asking', async ({ page }) => {
  await answering(page)
  await open(page)
  await page.getByRole('radio', { name: 'Original' }).check()
  await expect(original(page)).toHaveAttribute('sandbox', '')
  await expect(original(page)).not.toHaveAttribute('src', /pictures/)
  await press(page, 'Carregar')
  await expect(original(page)).toHaveAttribute('src', /pictures=1/)
})

test('everybody who had it can be answered', async ({ page }) => {
  await open(page)
  await page.getByRole('radio', { name: 'Todos os 3' }).check()
  await expect(page.getByText('Para Escola Girassol e mais 2')).toBeVisible()
  await page.getByRole('radio', { name: 'Só Escola Girassol' }).check()
  await expect(page.getByText('Para escola@exemplo.com')).toBeVisible()
  await row(page, 'Carla Mendes').click()
  await expect(page.getByRole('radio', { name: /Todos/ })).toHaveCount(0)
})

test('what was just sent is stopped and is a draft again', async ({ page }) => {
  await open(page)
  await press(page, 'Enviar')
  await expect(page.getByText('Enviado para Escola Girassol')).toBeVisible()
  await press(page, 'Desfazer')
  await expect(page.getByText('Enviado para Escola Girassol')).toHaveCount(0)
  // Sending closed it: it is back among the ones ready, and opens as it was left.
  await row(page, 'Escola Girassol').click()
  await expect(written(page)).toHaveValue(/Confirmo a presença do Théo/)
})

test('the signature and the other address of an account are kept', async ({ page }) => {
  await atDrawingHour(page)
  await page.goto('/?scene=life#/email/ligar')
  await press(page, 'Assinatura e envio: Pessoal')
  const form = page.getByRole('dialog')
  await expect(form.getByLabel('Assinatura')).toHaveValue(/Marina Souza/)
  await form.getByLabel('Outro endereço seu').fill('eu@recusado.exemplo.com')
  await form.getByRole('button', { name: 'Salvar' }).click()
  await expect(form.getByRole('alert')).toBeVisible()
  await form.getByLabel('Outro endereço seu').fill('contato@exemplo.com')
  await form.getByRole('button', { name: 'Salvar' }).click()
  await expect(form).toHaveCount(0)
})

test('new mail is told by a dot until it is looked at', async ({ page }) => {
  await atDrawingHour(page)
  await page.goto('/?scene=life&mail=new#/')
  await expect(page.getByText('Novo e-mail')).toHaveCount(1)
  await page.goto('/?scene=life&mail=new#/email')
  await expect(page.getByText('Ivo escreveu no seu estilo')).toBeVisible()
  await expect(page.getByText('Novo e-mail')).toHaveCount(0)
})

for (const [theme, colorScheme] of [['claro', 'light'], ['escuro', 'dark']] as const) {
  for (const width of [1440, 390]) {
    test(`the pieces of the whole e-mail, ${theme} at ${width}`, async ({ page }) => {
      // What fades in is taken as it ends, not half way.
      const shot = (name: string) => page.screenshot({ path: `shots/${name}-${theme}-${width}.png`, animations: 'disabled' })
      await page.setViewportSize({ width, height: width === 390 ? 844 : 900 })
      await page.emulateMedia({ colorScheme })
      await answering(page)
      await atDrawingHour(page)
      await page.goto('/?scene=life&mail=new#/')
      await expect(page.getByText('Novo e-mail')).toHaveCount(1)
      await expect(page.locator('#opening')).toHaveCount(0)
      await shot('f462')
      await page.goto('/?scene=life#/email')
      if (width === 390) await row(page, 'Escola Girassol').click()
      await expect(page.getByText('PDF, 180 KB')).toBeVisible()
      await shot('f452')
      await page.getByRole('radio', { name: 'Todos os 3' }).check()
      await expect(page.getByText('Para Escola Girassol e mais 2')).toBeVisible()
      await shot('f455')
      await page.getByRole('radio', { name: 'Original' }).check()
      await expect(original(page).contentFrame().getByRole('heading')).toBeVisible()
      await shot('f456')
      if (width === 390) await page.getByRole('link', { name: 'Voltar' }).click()
      await page.getByRole('main').getByRole('button', { name: 'Escrever', exact: true }).click()
      const form = page.getByRole('dialog', { name: 'Escrever e-mail' })
      await form.getByLabel('Para', { exact: true }).fill('escola@exemplo.com')
      await form.getByRole('button', { name: 'Cópia', exact: true }).click()
      await form.getByLabel('Assunto', { exact: true }).fill('Autorização do passeio')
      await form.getByLabel('Texto', { exact: true }).fill('Bom dia! Segue a autorização assinada.')
      await form.locator('input[type="file"]').setInputFiles({ name: 'autorizacao-assinada.pdf', mimeType: 'application/pdf', buffer: Buffer.alloc(196_000) })
      await expect(form.getByText('PDF, 196 KB')).toBeVisible()
      await shot('f453')
      await form.getByRole('button', { name: 'Enviar' }).click()
      await expect(page.getByText('Enviado para escola@exemplo.com')).toBeVisible()
      await shot('f454')
      await page.goto('/?scene=life#/email/ligar')
      await press(page, 'Assinatura e envio: Pessoal')
      await expect(page.getByRole('dialog')).toBeVisible()
      await shot('f457')
    })
  }
}
