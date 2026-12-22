import { later } from '../lib/lazy'

/** One download for the two panels, asked for from the computer's screen and from the phone's. */
export const panelPart = later(() => import('./Panel.svelte'))
