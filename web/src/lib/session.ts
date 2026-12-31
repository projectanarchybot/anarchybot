/** Entering with the code the program shows. */
export type Entry = { is: 'in' | 'wrong' | 'unreachable' } | { is: 'locked'; until: number }

export const CODE_DIGITS = 6

/** The digits of what was typed or pasted, however it was written. */
export const codeDigits = (typed: string): string => typed.replace(/\D/g, '').slice(0, CODE_DIGITS)

/** Asks to be let in. Nothing when the server could not be reached. */
const knock = (body: object): Promise<Response | undefined> =>
  fetch('/session', { method: 'POST', headers: { 'Content-Type': 'application/json' }, body: JSON.stringify(body) }).catch(() => undefined)

export async function enter(code: string): Promise<Entry> {
  const reply = await knock({ code })
  if (reply?.ok) return { is: 'in' }
  if (reply?.status === 401) return { is: 'wrong' }
  if (reply?.status === 429) return { is: 'locked', until: Date.now() + Number(reply.headers.get('Retry-After') ?? 60) * 1000 }
  return { is: 'unreachable' }
}

/** `already`: this browser was in, and the invitation was not spent. */
export type Acceptance = 'in' | 'already' | 'wrong' | 'name' | 'unreachable' | 'waiting' | 'taken'

const ACCEPTED: Partial<Record<number, Acceptance>> = { 202: 'waiting', 204: 'in', 401: 'wrong', 409: 'already', 422: 'name', 423: 'taken' }

export async function accept(invite: string, name: string): Promise<Acceptance> {
  const reply = await knock({ invite, name })
  return (reply && ACCEPTED[reply.status]) ?? 'unreachable'
}
