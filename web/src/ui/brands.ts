/**
 * The marks of companies, each a file its company published, untouched: `docs/brands.md` says where it came from.
 * They only tell which service is which, and are never drawn by us nor used as part of our own look.
 */
import { urlOf } from '../browser/address'

const files = import.meta.glob<string>('../brands/*.webp', { eager: true, query: '?url&no-inline', import: 'default' })

/** Each by what its file is called. */
export const byFileName = (found: Record<string, string>): Partial<Record<string, string>> =>
  Object.fromEntries(Object.entries(found).map(([path, url]) => [path.slice(path.lastIndexOf('/') + 1, path.lastIndexOf('.')), url]))

export const brands = byFileName(files)

/** What the program calls by a name other than that of its file. */
const ALSO: Partial<Record<string, string>> = { codex: 'openai' }

/** Whose an address is, by how it ends. */
const HOSTS: Record<string, string> = {
  'anthropic.com': 'claude',
  'asaas.com': 'asaas',
  'claude.com': 'claude',
  'cloudflare.com': 'cloudflare',
  'deepseek.com': 'deepseek',
  'digitalocean.com': 'digitalocean',
  'discord.com': 'discord',
  'drivemcp.googleapis.com': 'google-drive',
  'generativelanguage.googleapis.com': 'gemini',
  'github.com': 'github',
  'githubcopilot.com': 'github',
  'hostinger.com': 'hostinger',
  'kimi.com': 'kimi',
  'moonshot.ai': 'kimi',
  'openai.com': 'openai',
  'openrouter.ai': 'openrouter',
  'slack.com': 'slack',
}

/** The mark of a program, of a tool or of a service the program knows. */
export const markOf = (known: string): string | undefined => brands[ALSO[known] ?? known]

/** The mark of who answers at an address. The name the person gave it proves nothing. */
export function markAt(address: string): string | undefined {
  const host = urlOf(address)?.hostname ?? ''
  const end = Object.keys(HOSTS).find((one) => host === one || host.endsWith(`.${one}`))
  return end && brands[HOSTS[end]!]
}
