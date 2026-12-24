import { expect, test } from '@playwright/test'

/** The screens of who did not turn the advanced mode on. */
const PAGES = ['', '#/conversas', '#/conversa/viagem', '#/apps', '#/agentes/lia', '#/agentes/ivo', '#/rotinas', '#/fluxos', '#/configuracoes', '#/memoria', '#/sobre', '#/sobre/documentos', '#/sobre/esquecidas', '#/agenda', '#/email', '#/dinheiro', '#/listas', '#/saude', '#/arquivos', '#/paginas', '#/prontos', '#/equipe']

/** Words of who builds the program, which mean nothing to who only uses it. */
const FORBIDDEN = {
  'pt-BR': /(?<!\p{L})(agentes?|projetos?|skills?|cofre|conector(es)?|tokens?|sess(ão|ões)|motor(es)?|modelos?)(?!\p{L})/iu,
  'en-US': /\b(agents?|projects?|skills?|vault|connectors?|tokens?|sessions?|engines?|models?)\b/i,
}

for (const [locale, forbidden] of Object.entries(FORBIDDEN)) {
  test(`the simple screens use no word of who builds them, ${locale}`, async ({ browser }) => {
    const page = await browser.newPage({ locale })
    const found: string[] = []
    for (const address of PAGES) {
      await page.goto(`/?scene=day${address}`)
      await expect(page.getByRole('main')).toBeVisible()
      // What is shown, and what is only read aloud or shown on hover.
      const texts = await page.evaluate(() => [
        document.title,
        ...document.body.innerText.split('\n'),
        ...[...document.querySelectorAll('[aria-label], [title], [placeholder]')].flatMap((element) =>
          ['aria-label', 'title', 'placeholder'].map((name) => element.getAttribute(name) ?? ''),
        ),
      ])
      found.push(...texts.filter((text) => forbidden.test(text)).map((text) => `${address || '#/'}: ${text}`))
    }
    expect(found).toEqual([])
    await page.close()
  })
}
