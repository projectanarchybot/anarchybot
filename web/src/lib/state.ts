import type { Workspace } from './protocol'

export type BotState = 'waiting' | 'working' | 'thinking' | 'done' | 'listening' | 'resting'

/** For how long a bot that ended still says so to whoever already saw it. */
export const JUST_DONE_MS = 10 * 60_000

type Around = {
  /** The person is writing to it now. */
  listening: boolean
  /** It is the one the person talks to first, which listens whenever it has nothing else to do. */
  main?: boolean
  /** When the person last looked at what it said. */
  seenAt: number
  now: number
}

/**
 * What a bot is doing, of all there is to say the one that matters most. The order is the order of
 * the lines below: a request waiting for the person comes before anything.
 */
export function botState(
  { requests, live, agents }: Pick<Workspace, 'requests' | 'live' | 'agents'>,
  agentId: string,
  { listening, main, seenAt, now }: Around,
): BotState {
  if (requests.some((one) => one.agentId === agentId)) return 'waiting'
  for (const { activity } of live) {
    if (activity.agentId !== agentId || activity.state !== 'working') continue
    return activity.step || activity.writing ? 'working' : 'thinking'
  }
  const freeSince = agents.find((one) => one.id === agentId)?.freeSince
  if (freeSince !== undefined && (now - freeSince < JUST_DONE_MS || freeSince > seenAt)) return 'done'
  return listening || main ? 'listening' : 'resting'
}

/** The colour of the words that say a state, beside the drawing. */
export const STATE_TINTS: Record<BotState, string> = {
  waiting: 'text-orange-ink',
  working: 'text-green-ink',
  thinking: 'text-violet-ink',
  done: 'text-blue-ink',
  listening: 'text-muted',
  resting: 'text-muted',
}
