import type { Message, Reason } from './protocol'
import { remembered } from './storage'

// What a person began and did not send, and what they sent that the server never took: kept in
// their browser alone, until it goes, the conversation does or they sign out.

const DRAFT = 'anarchy.draft.'
const UNSENT = 'anarchy.unsent.'
const MOST = 100
const LONGEST = 20_000
/** How long the field rests before what is in it is written down: never at each key. */
const REST_MS = 500

type Kept = { by: string; at: number }
type Draft = Kept & { text: string }
/** A message that did not go. Without a reason, the page was left before the server answered. */
export type Unsent = { message: Message; reason?: Reason }
/** `begins` is the first message of a conversation, which the server does not know without it. */
type Outgoing = Kept & Unsent & { conversationId: string; begins?: true }

/** The fields still to be written down, by conversation. */
const resting = new Map<string, { timer: ReturnType<typeof setTimeout>; save: () => void }>()
/** On their way from this page: not yet to be said as not sent. */
const going = new Set<string>()

const flush = () => resting.forEach(({ save }) => save())
globalThis.addEventListener?.('pagehide', flush)
globalThis.document?.addEventListener('visibilitychange', flush)

function keys(prefix: string): string[] {
  try {
    return Object.keys(globalThis.localStorage ?? {}).filter((key) => key.startsWith(prefix))
  } catch {
    return []
  }
}

function read<T>(key: string): T | undefined {
  try {
    return (JSON.parse(remembered.read(key) ?? 'null') as T | null) ?? undefined
  } catch {
    return undefined
  }
}

/** Past the most that are kept, the ones written longest ago go. */
function write<T extends Kept>(prefix: string, name: string, value: T): void {
  remembered.write(prefix + name, JSON.stringify(value))
  const all = keys(prefix)
  if (all.length <= MOST) return
  const oldest = all.map((key) => [key, read<Kept>(key)?.at ?? 0] as const).sort((a, b) => a[1] - b[1])
  for (const [key] of oldest.slice(0, all.length - MOST)) remembered.write(key)
}

/** Writes down what is in the field once it rests; emptied, at once. */
export function rest(conversation: { readonly id: string; readonly draft: string }, by: string): void {
  const { id } = conversation
  clearTimeout(resting.get(id)?.timer)
  const save = () => {
    clearTimeout(resting.get(id)?.timer)
    resting.delete(id)
    const text = conversation.draft.slice(0, LONGEST)
    if (text.trim() === '') remembered.write(DRAFT + id)
    else write<Draft>(DRAFT, id, { by, at: Date.now(), text })
  }
  if (conversation.draft === '') save()
  else resting.set(id, { save, timer: setTimeout(save, REST_MS) })
}

export function draftOf(conversationId: string, by: string): string {
  const kept = read<Draft>(DRAFT + conversationId)
  return kept?.by === by ? kept.text : ''
}

export function sending(conversationId: string, by: string, message: Message, begins?: true): void {
  going.add(message.id)
  write<Outgoing>(UNSENT, message.id, { by, at: Date.now(), conversationId, message, begins })
}

/** The server has it, or the person took it out. */
export function forgetSent(messageId: string): void {
  going.delete(messageId)
  remembered.write(UNSENT + messageId)
}

export function refused(messageId: string, reason: Reason): void {
  going.delete(messageId)
  const kept = read<Outgoing>(UNSENT + messageId)
  if (kept) remembered.write(UNSENT + messageId, JSON.stringify({ ...kept, reason }))
}

/** What this person sent and is not on its way, the oldest first. */
function outgoing(by: string): Outgoing[] {
  return keys(UNSENT)
    .flatMap((key) => {
      const one = read<Outgoing>(key)
      return one && one.by === by && !going.has(one.message.id) ? [one] : []
    })
    .sort((a, b) => a.at - b.at)
}

export function unsentOf(conversationId: string, by: string): Unsent[] {
  return outgoing(by)
    .filter((one) => one.conversationId === conversationId && !one.begins)
    .map(({ message, reason }) => ({ message, reason }))
}

/** The words of a conversation that never began, to be written again where one begins. Told once. */
export function takeUnstarted(by: string): string | undefined {
  const one = outgoing(by).find((other) => other.begins)
  if (one) forgetSent(one.message.id)
  return one?.message.text
}

/** A conversation that is gone takes with it what was kept of it. */
export function forget(conversationId: string): void {
  clearTimeout(resting.get(conversationId)?.timer)
  resting.delete(conversationId)
  remembered.write(DRAFT + conversationId)
  for (const key of keys(UNSENT)) {
    if (read<Outgoing>(key)?.conversationId === conversationId) remembered.write(key)
  }
}

/** Nothing of who left stays for whoever comes next. */
export function forgetAll(): void {
  for (const { timer } of resting.values()) clearTimeout(timer)
  resting.clear()
  going.clear()
  for (const key of [...keys(DRAFT), ...keys(UNSENT)]) remembered.write(key)
}
