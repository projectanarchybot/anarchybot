/** Moving a line of a list, and the mark of a pinned one: both come after the first screen. */
import { later } from '../lib/lazy'

export const arrange = later(() => import('./Arrange.svelte'))
export const pinMark = later(() => import('./PinMark.svelte'))
