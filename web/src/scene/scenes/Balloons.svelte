<script module lang="ts">
  import { DARK_INK, LIGHT_INK, type Look } from '../scenes'

  export const look = (night: boolean): Look => ({
    sky: night ? ['#0e1a2e', '#27425f'] : ['#8ccbff', '#ddf1ff'],
    menu: night ? '#1a2230' : '#ffffff',
    light: !night,
    ink: night ? LIGHT_INK : DARK_INK,
  })

  /** Each balloon: how far across and from the bottom, how wide, its cloth and its stripe. */
  const BALLOONS = [
    { at: 0.14, up: 122, size: 34, cloth: 'var(--orange)', stripe: '#ffd86b' },
    { at: 0.45, up: 98, size: 46, cloth: 'var(--violet)', stripe: 'var(--pink)' },
    { at: 0.79, up: 112, size: 38, cloth: 'var(--green)', stripe: 'var(--blue)' },
  ]
</script>

<script lang="ts">
  import Cloud from '../Cloud.svelte'
  import type { SceneProps } from '../scenes'
  import { ground } from '../shapes'

  let { w, h, u, night }: SceneProps = $props()
  const cloud = $derived(night ? '#35506e' : '#fff')
</script>

<Cloud x={w * 0.05} y={h - 62 * u} k={1.1 * u} fill={cloud} />
<Cloud x={w * 0.66} y={h - 128 * u} k={0.7 * u} fill={cloud} />
{#each BALLOONS as balloon (balloon.at)}
  {const size = $derived(balloon.size * u)}
  <g transform="translate({w * balloon.at} {h - balloon.up * u})">
    <path d="M20 0A20 20 0 0 1 40 20C40 31 30 36 26 44H14C10 36 0 31 0 20A20 20 0 0 1 20 0Z" transform="scale({size / 40})" fill={balloon.cloth} />
    <path d="M7.2 0C16 10 16 32 10 44H4.4C-1.6 32 -1.6 10 7.2 0Z" transform="translate({size * 0.32} 0) scale({size / 40})" fill={balloon.stripe} />
    <rect x={size * 0.37} y={size * 1.17} width={size * 0.26} height={size * 0.17} rx={size * 0.04} fill="#0b0c0e" />
  </g>
{/each}
<Cloud x={w * 0.62} y={h - 50 * u} k={1.3 * u} fill={cloud} />
<!-- A floor of clouds, the colour of the menu. -->
<path d={ground(w, h, (at) => h - 14 * u - Math.abs(Math.sin(at * Math.PI * 5 + 0.4)) * 11 * u)} fill={night ? '#1a2230' : '#fff'} />
