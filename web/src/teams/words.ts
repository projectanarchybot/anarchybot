/** The words of the ready teams, found by the keys the server says. */
import { t } from '../lib/page-texts'
import type { ReadyTeam } from '../lib/protocol'

export type TeamWords = { name: string; about: string; system: string; bots: Record<string, { name: string; area: string; does: string }>; numbers: Record<string, string> }

export const teamWords = (key: ReadyTeam['key']): TeamWords => t.teams.ready[key]
