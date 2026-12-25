<script module lang="ts">
  import { LIGHT_INK, type Look } from '../scenes'

  export const look = (night: boolean): Look => ({
    sky: night ? ['#07050f', '#161031'] : ['#2a1b66', '#161031'],
    menu: '#161031',
    ink: LIGHT_INK,
  })

  /** The small ones: how far across and from the bottom, how big and what colour. */
  const MOONS = [
    { at: 0.47, up: 112, r: 12, color: 'var(--blue)' },
    { at: 0.45, up: 40, r: 16, color: 'var(--pink)' },
    { at: 0.6, up: 132, r: 6, color: 'var(--green)' },
    { at: 0.32, up: 58, r: 4, color: '#f2bc33' },
  ]
</script>

<script lang="ts">
  import type { SceneProps } from '../scenes'
  import Stars from '../Stars.svelte'

  let { w, h, u }: SceneProps = $props()
  const ringed = $derived(w * 0.79)
</script>

<Stars {w} {h} n={46} {u} from={56} />
<circle cx={w * 0.16} cy={h - 84 * u} r={25 * u} fill="var(--orange)" />
<circle cx={w * 0.13} cy={h - 90 * u} r={6 * u} fill="#0b0c0e" opacity="0.22" />
<circle cx={w * 0.2} cy={h - 74 * u} r={4 * u} fill="#0b0c0e" opacity="0.22" />
<circle cx={ringed} cy={h - 62 * u} r={33 * u} fill="var(--violet)" />
<ellipse cx={ringed} cy={h - 62 * u} rx={52 * u} ry={10 * u} fill="none" stroke="#ffd86b" stroke-width={3.5 * u} />
<!-- The half of the planet in front of the ring. -->
<path d="M0 33A33 33 0 0 1 66 33A60 9 0 0 1 0 33Z" transform="translate({ringed - 33 * u} {h - 95 * u}) scale({u})" fill="var(--violet)" />
{#each MOONS as moon (moon.at)}
  <circle cx={w * moon.at} cy={h - moon.up * u} r={moon.r * u} fill={moon.color} />
{/each}
