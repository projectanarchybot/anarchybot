import { describe, expect, it } from 'vitest'
import { callsIn, choices, mentionAt, offersEveryone } from './mention'
import type { Agent } from './protocol'

const agent = (name: string): Agent => ({ id: name, name, role: '', engine: 'claude', model: '', shape: 'leaf', color: 'green' })
const names = (query: string, present: string[] = []) => {
  const found = choices(['Ivo', 'Tobias', 'Tomé'].map(agent), present, query)
  return found === 'whole' ? found : found.map((one) => one.name)
}

describe('mentionAt', () => {
  it.each([
    ['@', 1, { start: 0, query: '' }],
    ['Avisa, @to', 10, { start: 7, query: 'to' }],
    ['(@Zé', 4, { start: 1, query: 'Zé' }],
    ['@to depois', 3, { start: 0, query: 'to' }],
  ])('finds the call in "%s"', (text, caret, expected) => {
    expect(mentionAt(text, caret)).toEqual(expected)
  })

  it.each(['', 'sem nada', 'ana@exemplo', '@Nina ', '@Nina, veja'])('finds none in "%s"', (text) => {
    expect(mentionAt(text, text.length)).toBeUndefined()
  })
})

describe('callsIn', () => {
  it.each([
    ['', undefined],
    [' @Ni', undefined],
    ['v', ''],
    ['veja, @Ni', ''],
    ['@Nina ', '@Nina'],
    ['@Nina e @Ivo, vejam', '@Nina @Ivo'],
    ['ana@exemplo.com', ''],
  ])('knows who "%s" calls', (text, expected) => {
    expect(callsIn(text)).toBe(expected)
  })
})

describe('choices', () => {
  it('puts who is already in the conversation first', () => {
    expect(names('', ['Tomé'])).toEqual(['Tomé', 'Ivo', 'Tobias'])
  })

  it('ignores capitals and accents', () => {
    expect(names('TO')).toEqual(['Tobias', 'Tomé'])
    expect(names('tome')).toBe('whole')
  })

  it('leaves out who was removed', () => {
    const gone: Agent = { ...agent('Ivo'), removed: true }
    expect(choices([gone, agent('Tomé')], ['Ivo'], '')).toEqual([agent('Tomé')])
  })

  it('finds nobody for an unknown name', () => {
    expect(names('zeca')).toEqual([])
  })
})

describe('offersEveryone', () => {
  const team = ['Ivo', 'Tomé'].map(agent)

  it('is offered in a group as far as the word is typed', () => {
    expect(offersEveryone(team, ['Ivo', 'Tomé'], 'to', 'todos')).toBe(true)
    expect(offersEveryone(team, ['Ivo', 'Tomé'], 'todos', 'todos')).toBe('whole')
    expect(offersEveryone(team, ['Ivo', 'Tomé'], 'iv', 'todos')).toBe(false)
  })

  it('is not offered with one bot, nor when a bot has the name', () => {
    expect(offersEveryone(team, ['Ivo'], '', 'todos')).toBe(false)
    expect(offersEveryone([...team, agent('Todos')], ['Ivo', 'Tomé'], '', 'todos')).toBe(false)
  })
})

describe('called', () => {
  const agent = (name: string) => ({ id: name, name }) as Agent

  test('finds a whole name only, and no e-mail address', () => {
    const bots = [agent('Ana'), agent('Tobias')]

    expect(called(bots, '@Tobias quando vence?').map((one) => one.name)).toEqual(['Tobias'])
    expect(called(bots, '@Anabela e bia@Tobias.test')).toEqual([])
  })
})
