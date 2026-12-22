import { describe, expect, test } from 'vitest'
import type { Agent } from '../lib/protocol'
import { rows, share } from './rows'

const agent = (id: string): Agent => ({
  id,
  name: id,
  role: '',
  engine: 'claude',
  model: '',
  shape: 'shield',
  color: 'blue',
  ...(id.startsWith('gone') ? { removed: true } : {}),
})

const used = (agentId: string, spentUsd: number) => ({ agentId, turns: 1, tookMs: 10, spentUsd, limitUsd: 10 })

describe('the lines of the usage table', () => {
  test('put the deleted agents together, last and without a limit', () => {
    const lines = rows([used('gone-1', 3), used('nina', 2), { ...used('gone-2', 1), estimated: true }], agent)

    expect(lines.map((line) => line.agent?.id)).toEqual(['nina', undefined])
    expect(lines[1]).toEqual({ turns: 2, tookMs: 20, spentUsd: 4, estimated: true })
    expect(lines.map(share)).toEqual([0.2, undefined])
  })
})
