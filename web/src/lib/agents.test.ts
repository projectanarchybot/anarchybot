import { describe, expect, it } from 'vitest'
import { nameProblem, newProfile, sameProfile } from './page-agents'
import type { Agent, Workspace } from './protocol'

const nina: Agent = { id: 'n', name: 'Nina', role: '', engine: 'claude', model: 'a', shape: 'petals', color: 'violet' }
const gone: Agent = { ...nina, id: 'g', name: 'Ivo', removed: true }
const workspace: Workspace = { projects: [], models: { claude: ['a'], codex: ['b'] }, agents: [nina, gone], conversations: [], requests: [], live: [] }

describe('the name of an agent', () => {
  it.each([
    ['', 'missing'],
    ['Ana Paula', 'letters'],
    ['nina', 'taken'],
    ['Ivo', undefined],
    ['zé_2', undefined],
  ])('%s: %s', (name, problem) => expect(nameProblem(name, workspace.agents, 'other')).toBe(problem))

  it('is not taken by the agent being changed', () => expect(nameProblem('Nina', workspace.agents, 'n')).toBeUndefined())
})

it('a new agent looks like no other and takes the first model', () => {
  expect(newProfile(workspace)).toMatchObject({ shape: 'arch', color: 'orange', model: 'a', autonomy: 'ask' })
})

it('a field filled and emptied again is nothing to save', () => {
  const profile = newProfile(workspace)
  expect(sameProfile(profile, { limitUsd: undefined, ...profile })).toBe(true)
  expect(sameProfile(profile, { ...profile, tools: { ...profile.tools, web: true } })).toBe(false)
})
