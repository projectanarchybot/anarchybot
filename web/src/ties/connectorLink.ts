/**
 * The buttons that add an app to other programs carry its settings in the link. Only the name and
 * where the app is are ever taken from one: a key or a command inside it would be somebody else
 * choosing what this computer sends or runs.
 */
export type Linked = { name: string; address: string } | 'refused'

/** All a setting may bring. Anything else, and nothing of the link is used. */
const PLAIN = new Set(['name', 'type', 'transport', 'url'])
/** Names of what, in the path of the app, is a key. */
const SECRET = /key|token|secret|pass|auth|sig|cred/i
const SITES = /^(cursor\.com|(insiders\.)?vscode\.dev)$/

export function connectorLink(written: string): Linked | undefined {
  let link: URL
  try {
    link = new URL(written.trim())
  } catch {
    return
  }
  const web = link.protocol === 'https:' || link.protocol === 'http:'
  if (web && !(SITES.test(link.hostname) && link.pathname.includes('mcp'))) return
  if (!web && !/mcp/.test(link.host + link.pathname)) return

  const config = settings(link)
  if (!config) return
  const { url, name = link.searchParams.get('name') ?? '' } = config
  if (!Object.keys(config).every((key) => PLAIN.has(key)) || typeof url !== 'string' || typeof name !== 'string') return 'refused'
  return carriesKey(url) ? 'refused' : { name: name.slice(0, 40), address: url }
}

/** The settings, written whole as JSON or packed in `config`. */
function settings(link: URL): Record<string, unknown> | undefined {
  // A plus of the packed text comes back as a space.
  const packed = link.searchParams.get('config')?.replaceAll(' ', '+')
  try {
    const text = packed === undefined ? decodeURIComponent(link.search.slice(1)) : packed.startsWith('{') ? packed : unpacked(packed)
    const read: unknown = JSON.parse(text)
    return typeof read === 'object' && read !== null ? (read as Record<string, unknown>) : undefined
  } catch {
    return
  }
}

const unpacked = (packed: string): string =>
  new TextDecoder().decode(Uint8Array.from(atob(packed.replaceAll('-', '+').replaceAll('_', '/')), (letter) => letter.charCodeAt(0)))

/** Whether where the app is brings a key with it, or is not a place of the web at all. */
function carriesKey(address: string): boolean {
  try {
    const at = new URL(address)
    const web = at.protocol === 'https:' || at.protocol === 'http:'
    return !web || at.username !== '' || at.password !== '' || [...at.searchParams.keys()].some((key) => SECRET.test(key))
  } catch {
    return true
  }
}
