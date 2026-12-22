import { describe, expect, it } from 'vitest'
import { agentHref, newAgentHref, readRoute, REQUESTS, routineHref, ROUTINES, SETTINGS, settingsHref } from './route'

describe('addresses', () => {
  it.each([
    ['', { page: 'home' }],
    ['#/nova', { page: 'home' }],
    ['#/conversa/a%20b', { page: 'conversation', id: 'a b' }],
    ['#/agentes', { page: 'agents' }],
    [agentHref('nina'), { page: 'agents', id: 'nina' }],
    [newAgentHref(), { page: 'agents', id: 'novo' }],
    [newAgentHref('zé'), { page: 'agents', id: 'novo', suggestedName: 'zé' }],
    [REQUESTS, { page: 'requests' }],
    [ROUTINES, { page: 'routines' }],
    [routineHref('a b'), { page: 'routines', id: 'a b' }],
    [SETTINGS, { page: 'settings' }],
    [settingsHref('cofre'), { page: 'settings', group: 'cofre' }],
    [`${SETTINGS}/nada`, { page: 'settings' }],
  ])('%s is read back', (hash, route) => expect(readRoute(hash)).toEqual(route))
})
