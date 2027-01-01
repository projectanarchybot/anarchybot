import type { Settings, Workspace } from '../../lib/protocol'
import type { SettingsGroup } from '../../lib/route'
import type { GeneralSettings } from '../general/general.svelte'

/** What each section of the settings is given. `wanted` is the card its address asks for. */
export type Part = { workspace: Workspace; settings: Settings; general: GeneralSettings; wanted: SettingsGroup | undefined }
