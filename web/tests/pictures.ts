import type { Page } from '@playwright/test'

/** The demonstration serves no bytes: each of its pictures is a drawing with its own colours. */
const COLOURS: Record<string, [string, string]> = { convite: ['#8fb4d9', '#e8c9a0'], mapa: ['#8bc9a8', '#d9e8c9'], sala: ['#c9b8a0', '#efe6d8'] }

const drawn = ([from, to]: [string, string]) =>
  `<svg xmlns="http://www.w3.org/2000/svg" width="1200" height="800"><linearGradient id="g"><stop stop-color="${from}"/><stop offset="1" stop-color="${to}"/></linearGradient><rect width="1200" height="800" fill="url(#g)"/></svg>`

export const servePictures = (page: Page) =>
  page.route(/\/files\/(convite|mapa|sala)\b/, (route) => route.fulfill({ contentType: 'image/svg+xml', body: drawn(COLOURS[new URL(route.request().url()).pathname.split('/').pop()!]!) }))
