/** The scenes of the background, each drawn from data in a file of its own, downloaded when shown. */
import type { Component } from 'svelte'
import type { Scene } from '../lib/protocol'

/** A scene is drawn in a frame of `w` by `h`, standing on its bottom, its things `u` times as big. */
export type SceneProps = { w: number; h: number; u: number; night: boolean }

export type Look = {
  /** The sky, from the top down. */
  sky: [string, string]
  /** The colour of the menu, which is that of the ground of the scene. */
  menu: string
  /** What the menu shades to near its foot, where the scene calls for another colour there. */
  end?: string
  /** The menu is light, and what is written on it dark. */
  light?: boolean
  /** The colour of what is written over the sky, at the top. */
  ink: string
}

export type ScenePart = { default: Component<SceneProps>; look: (night: boolean) => Look }

export const DARK_INK = '#101214'
export const LIGHT_INK = '#ffffff'

export const SCENE_PARTS: Record<Scene, () => Promise<ScenePart>> = {
  garden: () => import('./scenes/Garden.svelte'),
  sea: () => import('./scenes/Sea.svelte'),
  mountains: () => import('./scenes/Mountains.svelte'),
  city: () => import('./scenes/City.svelte'),
  space: () => import('./scenes/Space.svelte'),
  balls: () => import('./scenes/Balls.svelte'),
  balloons: () => import('./scenes/Balloons.svelte'),
  photo: () => import('./scenes/Photo.svelte'),
}
