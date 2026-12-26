import { describe, expect, it } from 'vitest'
import { taskBot } from './tasks'

const bots = [
  { id: 'n', name: 'Nina' },
  { id: 'd', name: 'Dora' },
]

describe('whom a note of the board is for', () => {
  it('is the bot the note names, whole word only', () => {
    expect(taskBot('Dora vê o preço do salão', bots, 'n')?.id).toBe('d')
    expect(taskBot('Adora bolo', bots)?.id).toBe('n')
  })

  it('is else the bot of the board', () => {
    expect(taskBot('Mandar o convite', bots, 'd')?.id).toBe('d')
  })

  it('is nobody on a server with no bot', () => {
    expect(taskBot('Mandar o convite', [])).toBeUndefined()
  })
})
