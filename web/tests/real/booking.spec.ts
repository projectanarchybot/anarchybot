import { expect } from '@playwright/test'
import { say, test } from './server'
import { withShop } from './shop'

const PAGE = `<!doctype html><html lang="pt-BR"><title>Pousada</title>
<form method="post">
<label>Pessoas <input name="people" value="2 adultos" autofocus></label>
<p>Total: R$ 1.480,00</p>
<button>Reservar</button>
</form>
<p id="state">esperando</p>
<script>
document.forms[0].addEventListener('submit', (event) => {
  event.preventDefault()
  state.textContent = 'reservado'
})
</script></html>`

test('the last button of a page is pressed only after the person sees what was filled in', async ({ page, server }) => {
  await withShop(page, server, PAGE, 'esperando', async () => {
    await say(page, 'tool browser_press {"key":"Enter","question":"Reservar o quarto?"}')
    const asking = page.getByRole('region', { name: 'Reservar o quarto?' })
    await expect(asking).toContainText('2 adultos')
    await expect(asking).toContainText('R$ 1.480,00')
    await asking.getByRole('button', { name: 'Ver a página' }).click()
    const seen = page.getByRole('dialog', { name: 'A página' })
    await expect.poll(() => seen.getByRole('img').evaluate((image: HTMLImageElement) => image.naturalWidth)).toBeGreaterThan(0)
    await seen.getByRole('button', { name: 'Fechar' }).click()

    // The page shows what it pays: a tap does nothing, and the button is held for a second.
    const hold = asking.getByRole('button', { name: 'Segure para reservar' })
    await hold.click()
    await expect(hold).toBeVisible()
    await hold.click({ delay: 1300 })
    // A press answers with where it landed: what the page says now is read.
    await expect(page.locator('article').last()).toContainText('Pressed.')
    await say(page, 'tool browser_read {}')
    await expect(page.locator('article').last()).toContainText('reservado')
  })
})

const CHOICE = `<!doctype html><html lang="pt-BR"><title>Quartos</title>
<form method="post">
<input type="hidden" name="room" value="suite">
<button autofocus>Quero este</button>
</form>
<p>esperando</p></html>`

test('a bot that acts alone asks before a button it does not know sends a form', async ({ page, server }) => {
  await withShop(
    page,
    server,
    CHOICE,
    'esperando',
    async (_, posted) => {
      await say(page, 'tool browser_press {"key":"Enter"}')
      const asking = page.getByRole('region', { name: 'Apertar Quero este?' })
      await expect(asking).toBeVisible()
      expect(posted()).toBe(0)

      await asking.getByRole('button', { name: 'Quero este', exact: true }).click()
      await expect.poll(posted).toBe(1)
    },
    { acts: true },
  )
})
