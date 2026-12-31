import { describe, expect, it } from 'vitest'
import first from './en'
import spanish from './es'
import pages from './pages/en'
import spanishPages from './pages/es'
import extension from './pages/extension-en'
import spanishExtension from './pages/extension-es'
import help from './pages/help-en.json'
import spanishHelp from './pages/help-es.json'
import ready from './pages/ready-en'
import spanishReady from './pages/ready-es'
import registrations from './pages/registrations-en'
import spanishRegistrations from './pages/registrations-es'
import services from './pages/services-en'
import spanishServices from './pages/services-es'
import shop from './pages/shop-en'
import spanishShop from './pages/shop-es'
import skills from './pages/store-skills-en.json'
import spanishSkills from './pages/store-skills-es.json'

/** The name of every word held, as in `things.ready.contact`. */
function names(words: unknown, path: string): string[] {
  if (typeof words !== 'object' || words === null) return [path]
  return Object.entries(words).flatMap(([key, held]) => names(held, `${path}.${key}`))
}

/**
 * The types catch a word that is missing from most tables, but not from those kept by any key: there, who reads in
 * Spanish would see nothing or English. Each one is named, so that it can be written.
 */
describe('the Spanish words', () => {
  it.each([
    ['es', first, spanish],
    ['pages/es', pages, spanishPages],
    ['pages/extension-es', extension, spanishExtension],
    ['pages/help-es', help, spanishHelp],
    ['pages/ready-es', ready, spanishReady],
    ['pages/registrations-es', registrations, spanishRegistrations],
    ['pages/services-es', services, spanishServices],
    ['pages/shop-es', shop, spanishShop],
    ['pages/store-skills-es', skills, spanishSkills],
  ])('leave nothing out of %s', (file, english, ours) => {
    expect(names(ours, file)).toEqual(names(english, file))
  })
})
