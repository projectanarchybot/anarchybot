import type { CliEngine, Engine, Workspace } from './protocol'
import type { Words } from './words/pt'

/** Product names, the same in every language. */
export const engineNames: Record<CliEngine, string> = { claude: 'Claude', codex: 'Codex' }
export const engineOptions = (['claude', 'codex'] as const).map((value) => ({ value, label: engineNames[value] }))
export const isCliEngine = (id: string): id is CliEngine => Object.hasOwn(engineNames, id)
/** The programs that run the models. */
export const toolNames: Record<CliEngine, string> = { claude: 'Claude Code', codex: 'Codex' }
/** What an agent runs on, by name: another tool goes by the name the person knows it by. */
export function engineName({ engine, model }: { engine: Engine; model: string }, workspace?: Pick<Workspace, 'models'>): string {
  // One of a service goes by the name of the service: Codex only runs it.
  const service = workspace?.models.providers?.find((one) => model.startsWith(`@${one.id}:`))
  if (service) return service.name
  if (engine !== 'acp') return engineNames[engine]
  return workspace?.models.tools?.find((tool) => model.startsWith(`@${tool.id}:`))?.name ?? ''
}
/** Who makes each, whose own program is what gets installed. */
export const makerNames: Record<CliEngine, string> = { claude: 'Anthropic', codex: 'OpenAI' }
/** The words of the first screen in the language of the browser, for `speak`. */
export const firstWords = () => ({ pt: () => import('./words/pt'), en: () => import('./words/en'), es: () => import('./words/es') })[window.language]()
/** Each written in itself. */
export const languageNames = { pt: 'Português do Brasil', en: 'English', es: 'Español' }

/** Every word the person reads, in their language: only that one is downloaded. */
export let t: Words

/** Before anything that reads `t` is loaded, because many modules read it as they load. */
export function speak(words: Words): void {
  t = words
}
