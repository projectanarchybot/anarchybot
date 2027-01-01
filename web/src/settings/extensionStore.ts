import type { App } from '../lib/app.svelte'

/** The page of the extension in the store of Chrome: empty while it is not there. */
const EXTENSION_STORE: string = ''

/** Where to get it, for whoever has a bot to give a tab to. Nothing while there is no such page. */
export const extensionStore = (app: App): string | undefined => (app.participates && EXTENSION_STORE) || undefined
