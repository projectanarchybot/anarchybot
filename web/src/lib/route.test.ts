import { describe, expect, it } from 'vitest'
import { agentHref, newAgentHref, readRoute, routineHref, ROUTINES, SETTINGS, settingsHref, skillHref, SKILLS } from './route'

describe('addresses', () => {
  it.each([
    ['', { page: 'home' }],
    ['#/nova', { page: 'home' }],
    ['#/celular', { page: 'home', desk: 'phone' }],
    ['#/parar', { page: 'home', desk: 'stop' }],
    ['#/janela', { page: 'home', desk: 'window' }],
    ['#/conversa/a%20b', { page: 'conversation', id: 'a b' }],
    ['#/agentes', { page: 'agents' }],
    [agentHref('nina'), { page: 'agents', id: 'nina' }],
    [newAgentHref(), { page: 'agents', id: 'novo' }],
    [newAgentHref('zé'), { page: 'agents', id: 'novo', suggestedName: 'zé' }],
    [SKILLS, { page: 'skills' }],
    [skillHref('a b'), { page: 'skills', id: 'a b' }],
    [skillHref('pix', 'open'), { page: 'skills', id: 'pix', mode: 'open' }],
    [skillHref('pix', 'change'), { page: 'skills', id: 'pix', mode: 'change' }],
    [ROUTINES, { page: 'routines' }],
    [routineHref('a b'), { page: 'routines', id: 'a b' }],
    [SETTINGS, { page: 'settings' }],
    [settingsHref('cofre'), { page: 'settings', group: 'cofre' }],
    [`${SETTINGS}/nada`, { page: 'settings' }],
  ])('%s is read back', (hash, route) => expect(readRoute(hash)).toEqual(route))
})
