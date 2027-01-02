import { beforeAll, describe, expect, it } from 'vitest'
import type { App } from '../lib/app.svelte'
import { speakPages } from '../lib/page-texts'
import { speak } from '../lib/texts'
import pt from '../lib/words/pt'
import { t } from '../lib/page-texts'
import { addressOf, CARDS, findCards, hasSection, noteOf, OF_SERVER, PERSONAL, titleOf } from './findable'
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
    expect(findCards(person({}), 'som')).toContain('som')
    expect(findCards(person({}), 'som')).toContain('silencio')
    expect(findCards(person({}), 'GASTAR')).toContain('limite')
    expect(findCards(person({}), 'celular')).toContain('instalar')
    expect(findCards(person({}), 'preco')).toContain('limite')
    expect(findCards(person({}), '   ')).toEqual([])
  })

  // Catches the card of that very name below those that only have to do with it.
  it('puts first the card whose name has what was typed', () => {
    expect(findCards(person({}), 'som')[0]).toBe('som')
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

  it('leads to the section of the card', () => {
    expect(addressOf('limite', person({}))).toBe('#/configuracoes/provedores')
    expect(addressOf('servidores', person({}))).toBe('#/configuracoes/servidor')
    expect(addressOf('servidores', person({ owns: false }))).toBe('#/configuracoes/dispositivos')
    expect(addressOf('antigas', person({ owns: false }))).toBe('#/configuracoes/dados')
    expect(addressOf('pessoas', person({}))).toBe('#/configuracoes/pessoas')
    expect(addressOf('conectores', person({}))).toBe('#/configuracoes/conectores')
    expect(addressOf('ajuda', person({}))).toBe('#/configuracoes')
  })

  // Catches a section listed with nothing in it for this person, or hidden with something.
  it('has a section only with a card in it', () => {
    const viewer = person({ owns: false, manages: false, participates: false, assistantId: undefined })
    expect([...PERSONAL, ...OF_SERVER].filter((one) => hasSection(viewer, one))).toEqual(['perfil', 'aparencia', 'avisos', 'permissoes', 'dispositivos'])
    expect([...PERSONAL, ...OF_SERVER].filter((one) => hasSection(person({}), one))).toEqual([...PERSONAL, ...OF_SERVER])
  })
})
