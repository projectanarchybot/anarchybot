import { beforeAll, describe, expect, it } from 'vitest'
import type { App } from '../lib/app.svelte'
import { speakPages } from '../lib/page-texts'
import { speak } from '../lib/texts'
import pt from '../lib/words/pt'
import { t } from '../lib/page-texts'
import { addressOf, CARDS, findCards, noteOf, titleOf } from './findable'
import type { Findable } from './finding.svelte'

const all = Object.keys(CARDS) as Findable[]
const person = (more: Partial<App>) =>
  ({ owns: true, manages: true, participates: true, advanced: true, voice: true, assistantId: 'nina', workspace: { browser: {} }, ...more }) as unknown as App

// The words people use are told here in Portuguese, not in the English the other tests speak.
beforeAll(async () => {
  speak(pt)
  await speakPages()
})

describe('the search of the settings', () => {
  // Catches a card added without its words, or one whose name does not find it.
  it('finds every card by its name', () => {
    // The extension is not in the store of Chrome yet: its card is on no screen.
    for (const name of all.filter((one) => one !== 'extensao')) {
      const app = person(name === 'conta' ? { owns: false } : {})
      expect(findCards(app, titleOf(name)), name).toContain(name)
    }
  })

  it('finds by the words people use, with or without accents and capitals', () => {
    expect(findCards(person({}), 'som')).toContain('voz')
    expect(findCards(person({}), 'GASTAR')).toContain('limite')
    expect(findCards(person({}), 'celular')).toContain('instalar')
    expect(findCards(person({}), 'preco')).toContain('limite')
    expect(findCards(person({}), '   ')).toEqual([])
  })

  // Catches the list a card is found by being written under its name.
  it('never shows the words a card is found by', () => {
    for (const name of all) expect(noteOf(name, person({})) ?? '', name).not.toBe(t.finding.words[name])
    expect(noteOf('limite', person({}))).toBeUndefined()
  })

  // Catches the card coming back, by the search, while there is nowhere to install it from.
  it('offers no extension while it is not in the store', () => {
    expect(findCards(person({}), titleOf('extensao'))).not.toContain('extensao')
  })

  // Catches a result that leads to a card this person does not have.
  it('leaves out what is only of the owner', () => {
    expect(findCards(person({ owns: false }), 'gastar')).not.toContain('limite')
  })

  it('leads to the screen of the group on a phone and to the settings on a wide screen', () => {
    expect(addressOf('limite', person({}), true)).toBe('#/configuracoes/limite')
    expect(addressOf('limite', person({}), false)).toBe('#/configuracoes')
    expect(addressOf('servidores', person({ owns: false }), true)).toBe('#/configuracoes/acesso')
    expect(addressOf('pessoas', person({}), false)).toBe('#/configuracoes/pessoas')
  })
})
