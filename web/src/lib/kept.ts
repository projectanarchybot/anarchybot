import type { ConversationView } from './conversation.svelte'
import type { Message, NewMessage, Reason } from './protocol'
import { remembered } from './storage'

// What a person began and did not send, what they sent that the server never took, and what they
// changed in a text a bot left ready: kept in their browser alone, until it goes, the
// conversation does or they sign out.

const DRAFT = 'anarchy.draft.'
const UNSENT = 'anarchy.unsent.'
const READY = 'anarchy.ready.'
const MOST = 100
const LONGEST = 20_000
/** How long the field rests before what is in it is written down: never at each key. */
const REST_MS = 500

type Kept = { by: string; at: number }
type Draft = Kept & { text: string }
/** A message that did not go. Without a reason, the page was left before the server answered. */
export type Unsent = { message: NewMessage; reason?: Reason }
type Changed = Kept & { conversationId: string; text: string }
/** `begins` is the first message of a conversation, which the server does not know without it. */
type Outgoing = Kept & Unsent & { conversationId: string; begins?: true }

/** The fields still to be written down, by conversation. */
const resting = new Map<string, { timer: ReturnType<typeof setTimeout>; save: () => void }>()
/** What this page last read or wrote down of each field. */
const written = new Map<string, string>()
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
  // What was only shown is not written again: another tab may have sent it meanwhile.
  if (conversation.draft !== '' && conversation.draft === written.get(id)) return
  const save = () => {
    clearTimeout(resting.get(id)?.timer)
    resting.delete(id)
    const text = conversation.draft.slice(0, LONGEST)
    written.set(id, text)
    if (text.trim() === '') remembered.write(DRAFT + id)
    else write<Draft>(DRAFT, id, { by, at: Date.now(), text })
  }
  if (conversation.draft === '') save()
  else resting.set(id, { save, timer: setTimeout(save, REST_MS) })
}

function draftOf(conversationId: string, by: string): string {
  const kept = read<Draft>(DRAFT + conversationId)
  return kept?.by === by ? kept.text : ''
}

/** A text left ready under an answer, as the person changed it, by the answer. */
export function keepReady(conversationId: string, messageId: string, by: string, text: string): void {
  write<Changed>(READY, messageId, { by, at: Date.now(), conversationId, text: text.slice(0, LONGEST) })
}

export function readyOf(messageId: string, by: string): string | undefined {
  const kept = read<Changed>(READY + messageId)
  return kept?.by === by ? kept.text : undefined
}

/** Written down until the server says it has it, so that leaving the page meanwhile loses nothing. */
export function sending(view: ConversationView | undefined, conversationId: string, by: string, message: Message, begins?: true): void {
  // Sent before what writes the drafts was there: it is not a draft any more.
  if (draftOf(conversationId, by).trim() === message.text) remembered.write(DRAFT + conversationId)
  // Nothing of one that keeps nothing; what waits for files is kept with them.
  if (view && (view.title === '' || view.uploads.length > 0)) return
  going.add(message.id)
  write<Outgoing>(UNSENT, message.id, { by, at: Date.now(), conversationId, message, begins })
}

/** The server has it, or the person took it out. */
export function forgetSent(messageId: string): void {
  going.delete(messageId)
  remembered.write(UNSENT + messageId)
}

/** A message the server did not take leaves the thread and waits below it, saying why. */
export function refused(view: ConversationView | undefined, message: NewMessage, reason: Reason): void {
  const { id } = message
  going.delete(id)
  const kept = read<Outgoing>(UNSENT + id)
  if (kept) remembered.write(UNSENT + id, JSON.stringify({ ...kept, reason }))
  if (!view) return
  view.remove(id)
  if (view.expected?.after === id) view.expected = undefined
  view.unfail(id)
  // What was kept of it has all it went with.
  view.failed = [...view.failed, { message: kept?.message ?? message, reason }]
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

/** What was begun and what did not go, as this browser kept it, into a conversation on screen. */
export function bringBack(view: ConversationView, by: string, opened: boolean): void {
  // One that keeps nothing kept nothing.
  if (view.title === '') return
  if (opened && view.draft === '') {
    view.draft = draftOf(view.id, by)
    written.set(view.id, view.draft)
  }
  const here = new Set([...view.messages, ...view.failed.map((one) => one.message)].map((one) => one.id))
  const more = outgoing(by).filter((one) => one.conversationId === view.id && !one.begins && !here.has(one.message.id))
  if (more.length > 0) view.failed = [...view.failed, ...more.map(({ message, reason }) => ({ message, reason }))]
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
  written.delete(conversationId)
  remembered.write(DRAFT + conversationId)
  for (const key of [...keys(UNSENT), ...keys(READY)]) {
    if (read<Outgoing | Changed>(key)?.conversationId === conversationId) remembered.write(key)
  }
}

/** Nothing of who left stays for whoever comes next. */
export function forgetAll(): void {
  for (const { timer } of resting.values()) clearTimeout(timer)
  resting.clear()
  written.clear()
  going.clear()
  for (const key of [...keys(DRAFT), ...keys(UNSENT), ...keys(READY)]) remembered.write(key)
}
