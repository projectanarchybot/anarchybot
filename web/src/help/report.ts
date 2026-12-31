/** The file of "Contar um problema": all of it is written here, so that all of it can be read before. */
import type { Problem } from '../lib/problems'
import type { PageWords } from '../lib/words/pages/pt'

export type Program = { version: string; device: string; errors: Problem[] }

const SYSTEMS = [
  [/Android/, 'Android'],
  [/iPhone|iPad/, 'iOS'],
  [/Windows/, 'Windows'],
  [/Mac OS X/, 'macOS'],
  [/Linux/, 'Linux'],
] as const
const BROWSERS = [
  [/Edg\//, 'Edge'],
  [/OPR\//, 'Opera'],
  [/Firefox\//, 'Firefox'],
  [/Chrome\//, 'Chrome'],
  [/Safari\//, 'Safari'],
] as const

/** Only the names of the system and the browser, out of what the browser says of itself. */
export function device(agent: string): string {
  const named = (names: typeof SYSTEMS | typeof BROWSERS) => names.find(([shape]) => shape.test(agent))?.[1]
  return [named(SYSTEMS), named(BROWSERS)].filter(Boolean).join(', ') || '?'
}

const when = (at: number): string => new Date(at).toLocaleString('sv').slice(0, 16)

export function reportText(words: PageWords['helpDesk']['file'], said: string, program?: Program): string {
  const lines = [words.heading, '', `${words.happened}:`, said.trim() || words.nothing]
  if (program) {
    const errors = program.errors.map((one) => `- ${[when(one.at), one.reason, one.code].filter(Boolean).join(' ')}`)
    lines.push('', `${words.program}:`, `${words.version}: ${program.version}`, `${words.device}: ${program.device}`)
    lines.push(`${words.errors}: ${errors.length > 0 ? '' : words.noErrors}`.trimEnd(), ...errors)
  }
  return `${lines.join('\n')}\n`
}
