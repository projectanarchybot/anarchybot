/** Which scene is on screen, by what the person chose, the day and the hour. */
import type { App } from '../lib/app.svelte'
import { SCENES, type Background, type BackgroundChoice, type Scene } from '../lib/protocol'
import { remembered } from '../lib/storage'

const KEY = 'background'
/** What a person has before they choose. */
export const START: Background = { way: 'home', scene: 'mountains', hour: true, daily: false, plain: false }

/** A photo to draw, and the file of one that is not kept yet. */
type Photo = { color: string; url: string; made?: Blob }

/** What the window of the background shows in the menu before it is saved. No photo is `null`. */
export const tried = $state<{ choice?: BackgroundChoice; photo?: Photo | null }>({})

/** The photo on screen: the one being tried, or the one kept. */
export function photoOf(app: App, { photo }: Background): Photo | undefined {
  if (tried.photo !== undefined) return tried.photo ?? undefined
  const url = photo && app.photoAddress(photo.taken)
  return url ? { color: photo.color, url } : undefined
}

/** What the server told, or before it tells, what this device was last told. */
export function known(told: Background | undefined): Background {
  if (told) return told
  try {
    return { ...START, ...(JSON.parse(remembered.read(KEY) ?? '{}') as Partial<Background>) }
  } catch {
    return START
  }
}

export function keep(told: Background): void {
  remembered.write(KEY, JSON.stringify(told))
}

/** The days since 1970 by the calendar of this device, so that each has its scene from midnight on. */
const dayOf = (time: Date): number => Math.floor((time.getTime() - time.getTimezoneOffset() * 60_000) / 86_400_000)

/** The scene chosen, or each day the next of the list, where a photo takes part only when there is one. */
export function sceneOf({ scene, daily }: BackgroundChoice, photo: boolean, time: Date): Scene {
  if (!daily) return scene
  const there = SCENES.filter((one) => one !== 'photo' || photo)
  return there[dayOf(time) % there.length]!
}

/** By the clock of the device, from six to six, or else by the theme. */
export function isNight(byHour: boolean, dark: boolean, time: Date): boolean {
  const hour = time.getHours()
  return byHour ? hour < 6 || hour >= 18 : dark
}
