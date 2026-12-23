import { expect } from '@playwright/test'
import { begin, createAgent, enter, say, settled, test } from './server'

test('an answer says what it read, the source opens it, and it stays as gone once deleted', async ({ page, server }) => {
  await enter(page, server)
  await createAgent(page, 'Nina')
  await begin(page, 'tool things_put {"items":[{"kind":"task","title":"Pagar o aluguel"}]}')
  await settled(page, 2)
  const sources = page.getByRole('list', { name: 'De onde veio' })
  // Writing is not reading.
  await expect(sources).toHaveCount(0)

  await say(page, 'tool things_find {"text":"aluguel"}')
  await settled(page, 4)
  await expect(sources.getByRole('listitem')).toContainText('Pagar o aluguel')
  const conversation = page.url()
  const id = /[0-9a-f]{32}(?= task)/.exec(await page.locator('article').last().innerText())?.[0]
  await sources.getByRole('button', { name: /Pagar o aluguel/ }).click()
  await expect(page).toHaveURL(new RegExp(`#/quadro/${id}$`))
  await expect(page.getByRole('dialog')).toBeVisible()

  await page.goto(conversation)
  await say(page, `tool things_remove {"ids":["${id}"]}`)
  await settled(page, 6)
  await page.reload()
  await expect(sources.getByRole('listitem')).toContainText('Apagado')
  await expect(sources.getByRole('button')).toHaveCount(0)
})
