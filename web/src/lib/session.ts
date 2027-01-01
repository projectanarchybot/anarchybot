/** Asks to be let in. Nothing when the server could not be reached. */
const knock = (body: object): Promise<Response | undefined> =>
  fetch('/session', { method: 'POST', headers: { 'Content-Type': 'application/json' }, body: JSON.stringify(body) }).catch(() => undefined)

/** Entering with an invitation. `already`: this browser was in, and the invitation was not spent. */
export type Acceptance = 'in' | 'already' | 'wrong' | 'name' | 'unreachable'

const ACCEPTED: Partial<Record<number, Acceptance>> = { 204: 'in', 401: 'wrong', 409: 'already', 422: 'name' }

export async function accept(invite: string, name: string): Promise<Acceptance> {
  const reply = await knock({ invite, name })
  return (reply && ACCEPTED[reply.status]) ?? 'unreachable'
}
