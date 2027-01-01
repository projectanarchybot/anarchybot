import { beforeAll, describe, expect, it } from 'vitest'
import { answersWith, effortsOf, nameProblem, newProfile, sameProfile, namesOf } from './page-agents'
import { speakPages } from './page-texts'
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

describe('a model and how hard it works', () => {
  // Tests speak English.
  beforeAll(speakPages)

  it('sets the levels in their order, one not known here last, and the ways of working apart', () => {
    const offer = { id: 'a', name: 'A', efforts: ['turbo', 'max', 'ultra', 'low', 'ultracode'] }
    expect(effortsOf(offer)).toEqual({ levels: ['low', 'max', 'turbo'], modes: ['ultracode', 'ultra'] })
  })

  it('says both, by the names the tool gives an older model, and no level where there is none', () => {
    const older = { id: 'claude-a-1', name: 'A 1', older: true }
    const told: Workspace = { ...workspace, models: { ...workspace.models, offers: { claude: [older], codex: [] } } }
    expect(answersWith({ ...nina, effort: 'medium' }, told)).toBe('a, medium')
    expect(answersWith({ ...nina, model: 'claude-a-1', effort: 'turbo' }, told)).toBe('A 1, turbo')
    expect(answersWith(nina, told)).toBe('a')
  })
})

// Catches "used by ?" for a bot that is no longer on the team.
it('names only who is still on the team', () => {
  expect(namesOf(workspace.agents, [gone.id, nina.id, 'unknown'])).toEqual([nina.name])
})
