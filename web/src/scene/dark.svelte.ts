/** Whether the screen is dark now, by the theme chosen on this device or that of the system. */
import { MediaQuery } from 'svelte/reactivity'
import { readTheme, watchLook } from '../lib/preferences'

const system = new MediaQuery('(prefers-color-scheme: dark)')
let theme = $state(readTheme())
watchLook(() => (theme = readTheme()))

export const dark = (): boolean => theme === 'dark' || (theme === 'system' && system.current)
