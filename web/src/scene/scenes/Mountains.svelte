<script module lang="ts">
  import { DARK_INK, LIGHT_INK, type Look } from '../scenes'

  export const look = (night: boolean): Look => ({
    sky: night ? ['#0d1626', '#38415c'] : ['#dde9f7', '#f9e3da'],
    menu: '#1e2a3a',
    ink: night ? LIGHT_INK : DARK_INK,
  })

  /** Each mountain: how far across and how wide, in parts of the width, how tall and its colour. */
  const PEAKS = [
    { at: -0.12, wide: 0.6, tall: 66, color: '#8ea3bf' },
    { at: 0.5, wide: 0.66, tall: 78, color: '#7489a8' },
    { at: 0.16, wide: 0.62, tall: 92, color: '#536a8b' },
  ]
  /** Where the pines stand. */
  const PINES = [0.05, 0.13, 0.2, 0.68, 0.78, 0.86, 0.95]
  /** The part of a mountain the snow covers. */
  const SNOW = 0.3
</script>

<script lang="ts">
  import type { SceneProps } from '../scenes'
  import { ground, wave } from '../shapes'
  import Stars from '../Stars.svelte'

  let { w, h, u, night }: SceneProps = $props()
</script>

{#if night}<Stars {w} h={h * 0.5} n={22} {u} from={56} />{/if}
<circle cx={w * 0.65} cy={h - 92 * u} r={17 * u} fill={night ? '#f3f0e2' : '#ff9a6b'} />
{#each PEAKS as peak (peak.color)}
  {const wide = $derived(w * peak.wide)}
  {const tall = $derived(peak.tall * u)}
  {const top = $derived(h - tall - 20 * u)}
  <path d="M0 {tall}L{wide / 2} 0L{wide} {tall}Z" transform="translate({w * peak.at} {top})" fill={peak.color} />
  <path
    d="M0 {tall * SNOW}L{(wide / 2) * SNOW} 0L{wide * SNOW} {tall * SNOW}L{wide * SNOW * 0.72} {tall * SNOW * 0.78}L{wide * SNOW * 0.5} {tall * SNOW * 1.12}L{wide * SNOW * 0.28} {tall * SNOW * 0.78}Z"
    transform="translate({w * peak.at + (wide / 2) * (1 - SNOW)} {top})"
    fill="#fff"
  />
{/each}
<path d={ground(w, h, wave(h - 28 * u, 5 * u, 1.3, 1))} fill="#34465e" />
{#each PINES as at, i (at)}
  {const size = $derived((26 + ((i * 5) % 13)) * u)}
  <path d="M10 0L17 13H13.5L20 26H0L6.5 13H3Z" transform="translate({w * at - 9 * u} {h - 16 * u - size}) scale({size / 26})" fill="#0f1b29" />
{/each}
<path d={ground(w, h, wave(h - 17 * u, 3 * u, 1.5, 3))} fill="#1e2a3a" />
