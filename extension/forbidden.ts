/**
 * Where the tab a person gave never goes, and what is never typed. The server has the same rules,
 * from the same file, and refuses on its own: neither trusts the other.
 */
import rules from '../crates/browser/src/forbidden.json' with { type: 'json' }

/** Whether a bot is never let into the page at this address. Anything that is not a page of the web is. */
export function forbidden(address: string): boolean {
  const url = address.toLowerCase()
  const rest = /^https?:\/\/(.*)$/s.exec(url)?.[1]
  if (rest === undefined) return true
  const cut = rest.search(/[/?#]/)
  const [before, after] = cut < 0 ? [rest, ''] : [rest.slice(0, cut), rest.slice(cut)]
  const authority = before.slice(before.lastIndexOf('@') + 1)
  const host = (authority.startsWith('[') ? authority.slice(1).split(']')[0]! : authority.split(':')[0]!).replace(/\.+$/, '')
  if (!host) return true
  const ends = (end: string) => host === end || host.endsWith(`.${end}`)
  // What was looked for says nothing of where one is.
  const fragment = after.includes('#') ? after.slice(after.indexOf('#') + 1) : ''
  const path = after.split(/[?#]/)[0]!
  return (
    rules.hosts.some(ends) ||
    rules.endings.some(ends) ||
    rules.labels.some((word) => host.split('.').some((label) => label.includes(word))) ||
    rules.pages.some((page) => `${host}${path}`.startsWith(page)) ||
    rules.paths.some((word) => path.includes(word) || fragment.includes(word))
  )
}

/** Whether nothing is learned from a page: one no bot is let into, or one that seems to be about health. */
export function unlearnable(url: string, title: string): boolean {
  const said = `${url}\n${title}`.toLowerCase()
  return forbidden(url) || rules.health.some((word) => said.includes(word))
}

/** Whether what a field is described with says only the person types in it. */
export function secretWords(autocomplete: string, described: string): boolean {
  const tokens = autocomplete.toLowerCase().split(/\s+/)
  if (tokens.some((token) => token.startsWith('cc-') || ['one-time-code', 'current-password', 'new-password'].includes(token))) return true
  const said = described.toLowerCase()
  const whole = said.split(/[^\p{L}\p{N}]+/u)
  return [...rules.payment, ...rules.secret].some((word) => said.includes(word)) || rules.alone.some((word) => whole.includes(word))
}
