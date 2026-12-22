import { expect, type Page } from '@playwright/test'

export const composer = (page: Page) => page.getByRole('textbox', { name: 'Escreva para o time' })

export async function say(page: Page, text: string) {
  await composer(page).fill(text)
  await composer(page).press('Enter')
}

/** A conversation of the made-up project where nobody is at work yet. */
export const QUIET = '/?scene=still#/conversa/agenda'
