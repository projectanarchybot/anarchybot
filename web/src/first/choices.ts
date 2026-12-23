import type { Talk } from '../agents/talk'
import type { AgentColor, AgentShape, FirstBot } from '../lib/protocol'

/** What the first step asks about the main bot. */
export type Main = { name: string; shape: AgentShape; color: AgentColor; talk: Talk; callsMe: string }

/** Who else helps: ready ones by key, and one the person describes. */
export type Helpers = { chosen: FirstBot['key'][]; own: { name: string; does: string } | undefined }
