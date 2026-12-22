/** Entering with the code the program shows. */
export type Entry = { is: 'in' | 'wrong' | 'unreachable' } | { is: 'locked'; until: number }

export const CODE_DIGITS = 6

/** The digits of what was typed or pasted, however it was written. */
export const codeDigits = (typed: string): string => typed.replace(/\D/g, '').slice(0, CODE_DIGITS)

export async function enter(code: string): Promise<Entry> {
  try {
    const reply = await fetch('/session', {
      method: 'POST',
      headers: { 'Content-Type': 'application/json' },
      body: JSON.stringify({ code }),
    })
    if (reply.ok) return { is: 'in' }
    if (reply.status === 401) return { is: 'wrong' }
    if (reply.status === 429) return { is: 'locked', until: Date.now() + Number(reply.headers.get('Retry-After') ?? 60) * 1000 }
  } catch {
    // Said below, like any answer that is not one of the expected.
  }
  return { is: 'unreachable' }
}
