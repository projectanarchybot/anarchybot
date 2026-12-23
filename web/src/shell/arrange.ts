/** Moving a line of a list, and the marks of a pinned and of a muted one: all come after the first screen. */
import { later } from '../lib/lazy'

export const arrange = later(() => import('./Arrange.svelte'))
export const pinMark = later(() => import('./PinMark.svelte'))
export const silentMark = later(() => import('./SilentMark.svelte'))
