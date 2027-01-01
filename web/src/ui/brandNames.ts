/** Which file of `brands/` tells whom. Apart from `brands.ts`, which only Vite reads, so that the apps take it from here too. */

/** What the program calls by a name other than that of its file. */
export const ALSO: Partial<Record<string, string>> = { codex: 'openai' }

/** Whose an address is, by how it ends. */
export const HOSTS: Record<string, string> = {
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
  'minimax.cn': 'minimax',
  'minimax.io': 'minimax',
  'moonshot.ai': 'kimi',
  'openai.com': 'openai',
  'openrouter.ai': 'openrouter',
  'slack.com': 'slack',
}
