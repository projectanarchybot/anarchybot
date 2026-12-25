<script module lang="ts">
  import { LIGHT_INK, type Look } from '../scenes'

  /** What a photo is darkened under while there is none: the colours of the evening of its drawing. */
  export const look = (night: boolean): Look => ({
    sky: night ? ['#8a4e33', '#5c3022'] : ['#f2b27c', '#c96f4a'],
    menu: '#4a2a1e',
    ink: LIGHT_INK,
  })
</script>

<script lang="ts">
  import { useApp } from '../../lib/app.svelte'
  import { known, photoOf } from '../choice.svelte'
  import type { SceneProps } from '../scenes'
  import { ground, wave } from '../shapes'

  let { w, h, u }: SceneProps = $props()

  const app = useApp()
  const photo = $derived(photoOf(app, known(app.background)))
  const id = $props.id()
  /** The top, where the head of the menu is read, is darkened enough for white on a white photo. */
  const veil = $derived(Math.min(h * 0.56, 96))
</script>

{#if photo}
  <linearGradient id="{id}-head" x2="0" y2="1">
    <stop offset="0" stop-opacity="0.62" />
    <stop offset="0.6" stop-opacity="0.58" />
    <stop offset="1" stop-opacity="0" />
  </linearGradient>
  <linearGradient id="{id}-foot" x2="0" y2="1">
    <stop offset="0" stop-color={photo.color} stop-opacity="0" />
    <stop offset="1" stop-color={photo.color} />
  </linearGradient>
  <image href={photo.url} width={w} height={h} preserveAspectRatio="xMidYMid slice" />
  <rect width={w} height={veil} fill="url(#{id}-head)" />
  <rect y={h * 0.7} width={w} height={h * 0.3} fill="url(#{id}-foot)" />
{:else}
  <circle cx={w * 0.72} cy={h - 90 * u} r={60 * u} fill="#ffe2b0" opacity="0.35" />
  <circle cx={w * 0.72} cy={h - 90 * u} r={30 * u} fill="#fff1d2" opacity="0.8" />
  <path d={ground(w, h, wave(h - 60 * u, 14 * u, 0.8, 0.2))} fill="#a9583c" />
  <path d={ground(w, h, wave(h - 36 * u, 10 * u, 1, 2.2))} fill="#7a3f2c" />
  <path d={ground(w, h, wave(h - 14 * u, 5 * u, 1.2, 4))} fill="#4a2a1e" />
{/if}
