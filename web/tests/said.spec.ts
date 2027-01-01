import { expect, test, type Page } from '@playwright/test'
import { emptySettings } from '../src/lib/demo/settings'
import type { Approval, Conversation, Message, Workspace } from '../src/lib/protocol'
import { Server, workspace } from './imitated'
import { dialog, press } from './named'
import { messageOf } from './talk'

const OPTIONS = 'Opções do que você disse'
const asked: Approval = { id: 'q1', kind: 'press', target: 'Mandar seus dados para a oficina', reason: 'Pedem nome, telefone e placa para marcar.', expiresAt: Date.now() + 3_600_000 }
const EXPLAINED = 'Para guardar o horário, a oficina quer saber quem vai e com qual carro.'

const said: Message = { id: 'p1', at: Date.now(), text: 'marca a revisão do carro para sexta' }
const answered: Message = { id: 'r1', agentId: 'nina', at: Date.now(), text: 'Mudei para sexta, às 9:00.' }

const conversation = (messages: Message[], more: Partial<Conversation> = {}): Conversation => ({
  id: 'c1',
  title: 'Carrinho vazio',
  agentIds: ['nina'],
  messages,
  hasOlder: false,
  activities: [],
  ...more,
})

/** Goes straight to the conversation: a phone shows the list over it otherwise. */
async function showing(page: Page, messages: Message[], more: Partial<Conversation> = {}, shown: Workspace = workspace): Promise<Server> {
  const server = await Server.on(page)
  await page.goto('/#/conversa/c1')
  await server.welcome(shown)
  await server.next('open')
  server.tell({ type: 'conversation', conversation: conversation(messages, more) })
  await expect(messageOf(page, messages.at(-1)!.id)).toBeVisible()
  return server
}

/** Opens the menu of what a person said. */
async function optionsOf(page: Page, id: string) {
  await messageOf(page, id).hover()
  await messageOf(page, id).getByRole('button', { name: OPTIONS }).click()
}

test('the last message is mended where it stands, and the arrows go back to what was before', async ({ page }) => {
  const server = await showing(page, [said, answered])
  const field = page.getByRole('textbox', { name: 'Sua mensagem, para editar' })

  await optionsOf(page, 'p1')
  await press(page, 'Editar')
  await expect(field).toBeFocused()
  await expect(field).toHaveValue(said.text)
  await expect(messageOf(page, 'p1').getByRole('button', { name: OPTIONS })).toHaveCount(0)
  await expect(page.getByText('A resposta antiga fica guardada. O que já foi enviado não volta.')).toBeVisible()
  await field.press('Escape')
  await expect(field).toHaveCount(0)
  await expect(messageOf(page, 'p1')).toContainText(said.text)
  await expect(page.getByRole('button', { name: 'Apagar', exact: true })).toHaveCount(0)

  await optionsOf(page, 'p1')
  await press(page, 'Editar')
  await field.fill('marca a revisão do carro para segunda')
  await field.press('Enter')
  expect(await server.reply('mend')).toMatchObject({ conversationId: 'c1', messageId: 'p1', message: { text: 'marca a revisão do carro para segunda' } })
  await expect(field).toHaveCount(0)

  const mended = { id: 'p2', at: Date.now(), text: 'marca para segunda', versions: { at: 2, of: 2 } }
  server.tell({ type: 'conversation', conversation: conversation([mended, answered]) })
  const versions = page.getByRole('group', { name: 'Versões da mensagem' })
  await expect(versions).toContainText('2 de 2')
  await expect(versions.getByRole('button', { name: 'Próxima versão' })).toBeDisabled()
  await versions.getByRole('button', { name: 'Versão anterior' }).click()
  expect(await server.reply('showVersion')).toMatchObject({ conversationId: 'c1', messageId: 'p2', version: 1 })
  // Once something was said after it, the arrows go and only which version it is stays.
  server.tell({ type: 'conversation', conversation: conversation([mended, answered, { id: 'p3', at: Date.now(), text: 'obrigada' }]) })
  await expect(versions.getByRole('button')).toHaveCount(0)
  await expect(versions).toContainText('2 de 2')
})

test('a request that waits is taken back before the message is mended', async ({ page }) => {
  await showing(page, [said, { ...answered, approval: asked }])
  await optionsOf(page, 'p1')
  await press(page, 'Editar')
  await expect(page.getByText('Responda o pedido antes de editar.')).toBeVisible()
  await expect(page.getByRole('textbox', { name: 'Sua mensagem, para editar' })).toHaveCount(0)
})

test('a message, or one file of it, is taken away only after the window says what goes', async ({ page }) => {
  const photo = { id: 'foto', name: 'painel.jpg', bytes: 90_000, kind: 'image' as const, messageId: 'p1' }
  const server = await showing(page, [said, answered], { attachments: [photo] })

  await optionsOf(page, 'p1')
  await press(page, 'Apagar')
  const whole = dialog(page, 'Apagar esta mensagem?')
  await expect(whole).toContainText('A resposta dela e a foto junto também saem. Nina deixa de considerar isso.')
  await whole.getByRole('button', { name: 'Cancelar' }).click()
  await expect(whole).toHaveCount(0)

  await optionsOf(page, 'p1')
  await press(page, 'Apagar')
  await whole.getByRole('button', { name: 'Apagar', exact: true }).click()
  expect(await server.reply('erase')).toEqual({ type: 'erase', request: expect.any(Number), conversationId: 'c1', messageId: 'p1' })
  await expect(whole).toHaveCount(0)

  await press(page, 'Remover painel.jpg')
  const file = dialog(page, 'Apagar esta foto?')
  await file.getByRole('button', { name: 'Apagar', exact: true }).click()
  expect(await server.reply('erase')).toMatchObject({ messageId: 'p1', attachmentId: 'foto' })
})

test('who only shares a conversation mends and takes away only what they wrote', async ({ page }) => {
  const messages = [
    { id: 'o1', at: Date.now(), text: 'Quem leva o carro?' },
    { id: 'b1', at: Date.now(), by: 'bia', text: 'Eu levo.' },
  ]
  await showing(page, messages, {}, { ...workspace, me: { id: 'bia', role: 'member' } })

  await optionsOf(page, 'o1')
  await expect(page.getByRole('button', { name: 'Fixar', exact: true })).toBeVisible()
  await expect(page.getByRole('button', { name: 'Editar', exact: true })).toHaveCount(0)
  await expect(page.getByRole('button', { name: 'Apagar', exact: true })).toHaveCount(0)
  await page.keyboard.press('Escape')

  await optionsOf(page, 'b1')
  await expect(page.getByRole('button', { name: 'Editar', exact: true })).toBeVisible()
  await expect(page.getByRole('button', { name: 'Apagar', exact: true })).toBeVisible()
})

test('a request not understood is said again above it, twice at most, and goes on waiting', async ({ page }) => {
  const server = await showing(page, [said, { ...answered, approval: asked }])
  const unclear = page.getByRole('button', { name: 'Não entendi' })

  await unclear.click()
  await expect(page.getByRole('button', { name: 'Explicando…' })).toBeVisible()
  expect(await server.reply('explain')).toMatchObject({ approvalId: 'q1' })
  const explained = (times: number) =>
    server.tell({ type: 'approval', conversationId: 'c1', messageId: 'r1', approval: { ...asked, explained: Array.from({ length: times }, (_, at) => `${at + 1}. ${EXPLAINED}`) } })
  explained(1)
  await expect(page.getByText(`1. ${EXPLAINED}`)).toBeVisible()
  await expect(page.getByRole('button', { name: 'Autorizar', exact: true })).toBeVisible()

  await unclear.click()
  await server.reply('explain')
  explained(2)
  await expect(page.getByText(`2. ${EXPLAINED}`)).toBeVisible()
  await expect(unclear).toHaveCount(0)
  await expect(page.getByRole('button', { name: 'Autorizar', exact: true })).toBeVisible()
})

/** The card of the old conversations, or that of backup where who is not the owner has them. */
async function openBackup(page: Page, shown: Workspace = workspace, part: 'antigas' | 'backup' = 'antigas'): Promise<Server> {
  const server = await Server.on(page)
  await page.goto(`/#/configuracoes/${part}`)
  await server.welcome(shown)
  await server.reply('settings', { settings: emptySettings })
  return server
}

// A week ahead of a date far enough for the day to be written the same wherever this runs.
const LEAVES = Date.UTC(2027, 0, 7, 15)
const leaving = {
  months: 12,
  conversations: [
    { conversationId: 'c1', title: 'Carrinho vazio', on: LEAVES },
    { conversationId: 'c2', title: 'Passeios em Olinda', on: LEAVES },
  ],
}

test('old conversations leave only when turned on, and one can be kept', async ({ page }) => {
  const server = await openBackup(page)
  await server.reply('leaving', { leaving: { conversations: [] } })
  const on = page.getByRole('switch', { name: 'Apagar conversas paradas' })
  await expect(on).not.toBeChecked()

  await on.click()
  expect(await server.reply('leaveOld', { leaving })).toMatchObject({ months: 12 })
  await expect(page.getByText('2 saem no dia 7 de janeiro')).toBeVisible()
  await page.getByRole('combobox', { name: 'Depois de' }).selectOption({ label: '6 meses sem ninguém escrever' })
  expect(await server.reply('leaveOld', { leaving: { ...leaving, months: 6 } })).toMatchObject({ months: 6 })

  await press(page, 'Ver')
  await press(page, 'Manter: Carrinho vazio')
  expect(await server.reply('keepOld', { leaving: { months: 6, conversations: [leaving.conversations[1]!] } })).toMatchObject({ conversationId: 'c1' })
  await expect(dialog(page, 'Conversas que vão sair')).not.toContainText('Carrinho vazio')
})

test('who is not the owner has only their old conversations where the backup is', async ({ page }) => {
  const server = await openBackup(page, { ...workspace, me: { id: 'bia', role: 'member' } }, 'backup')
  await server.reply('leaving', { leaving: { conversations: [] } })
  await expect(page.getByRole('switch', { name: 'Apagar conversas paradas' })).toBeVisible()
  await expect(page.getByRole('button', { name: 'Restaurar no tempo' })).toHaveCount(0)
})

// Pictures of the four parts, to be looked at beside the drawing.
for (const theme of ['light', 'dark'] as const) {
  for (const [width, height] of [[1440, 900], [390, 844]] as const) {
    const shot = (page: Page, part: string) => page.screenshot({ path: `shots/falas-${part}-${width}-${theme}.png` })

    test(`as drawn: what was said, ${width}, ${theme}`, async ({ page }) => {
      await page.emulateMedia({ colorScheme: theme, reducedMotion: 'reduce' })
      await page.setViewportSize({ width, height })
      const server = await showing(page, [{ ...said, versions: { at: 2, of: 2 } }, answered])
      await expect(page.getByRole('group', { name: 'Versões da mensagem' })).toBeVisible()
      // The logo of the opening is over the screen until it gives place to it.
      await expect(page.locator('#opening')).toHaveCount(0)
      await shot(page, 'versoes')
      await optionsOf(page, 'p1')
      await shot(page, 'menu')
      await press(page, 'Apagar')
      await expect(dialog(page, 'Apagar esta mensagem?')).toBeVisible()
      await shot(page, 'apagar')
      await page.keyboard.press('Escape')
      await optionsOf(page, 'p1')
      await press(page, 'Editar')
      await expect(page.getByRole('textbox', { name: 'Sua mensagem, para editar' })).toBeVisible()
      await shot(page, 'editar')
      await page.keyboard.press('Escape')
      server.tell({ type: 'conversation', conversation: conversation([said, { ...answered, approval: { ...asked, explained: [EXPLAINED] } }]) })
      await expect(page.getByText(EXPLAINED)).toBeVisible()
      await shot(page, 'nao-entendi')
    })

    test(`as drawn: old conversations, ${width}, ${theme}`, async ({ page }) => {
      await page.emulateMedia({ colorScheme: theme, reducedMotion: 'reduce' })
      await page.setViewportSize({ width, height })
      const server = await openBackup(page)
      await server.reply('leaving', { leaving })
      const see = page.getByRole('button', { name: 'Ver', exact: true })
      await see.scrollIntoViewIfNeeded()
      await shot(page, 'antigas')
      await see.click()
      await expect(dialog(page, 'Conversas que vão sair')).toBeVisible()
      await shot(page, 'antigas-lista')
    })
  }
}
