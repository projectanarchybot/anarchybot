import type { Engine } from './protocol'
import type { Words } from './words/pt'

/** Product names, the same in every language. */
export const engineNames: Record<Engine, string> = { claude: 'Claude', codex: 'Codex' }
export const engineOptions = (['claude', 'codex'] as const).map((value) => ({ value, label: engineNames[value] }))
/** The programs that run the models. */
export const toolNames: Record<Engine, string> = { claude: 'Claude Code', codex: 'Codex' }
export const installCommands: Record<Engine, string> = {
  claude: 'npm install -g @anthropic-ai/claude-code',
  codex: 'npm install -g @openai/codex',
}
/** Each written in itself. */
export const languageNames = { pt: 'Português do Brasil', en: 'English' }

/** Every word the person reads, in their language: only that one is downloaded. */
export let t: Words

/** Before anything that reads `t` is loaded, because many modules read it as they load. */
export function speak(words: Words): void {
  t = words
}
