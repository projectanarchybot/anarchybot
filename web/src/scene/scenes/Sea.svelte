<script module lang="ts">
  import { DARK_INK, LIGHT_INK, type Look } from '../scenes'

  export const look = (night: boolean): Look => ({
    sky: night ? ['#0a1730', '#1e3c66'] : ['#bfe3ff', '#eaf7ff'],
    menu: '#0b2d55',
    // Lighter water near the foot, held where the quieter words still read on it.
    end: night ? '#1e3c66' : '#24568c',
    ink: night ? LIGHT_INK : DARK_INK,
  })
</script>

<script lang="ts">
  import Cloud from '../Cloud.svelte'
  import type { SceneProps } from '../scenes'
  import { ground, wave } from '../shapes'

  let { w, h, u, night }: SceneProps = $props()
  const boat = $derived(w * 0.6)
</script>

<circle cx={w * 0.24} cy={h - 96 * u} r={20 * u} fill={night ? '#f3f0e2' : '#ffc94d'} />
<Cloud x={w * 0.8} y={h - 102 * u} k={0.85 * u} fill={night ? '#2b4a73' : '#fff'} />
<path d={ground(w, h, wave(h - 58 * u, 3.5 * u, 3))} fill="#58b0f2" />
<path d="M16 0V38H0C2 24 8 10 16 0Z" transform="translate({boat} {h - 104 * u}) scale({u})" fill="#fff" />
<path d="M0 0C8 8 12 18 13 30H0Z" transform="translate({boat + 19 * u} {h - 96 * u}) scale({u})" fill="var(--orange)" />
<path d="M0 0H46C44 9 38 13 30 13H14C7 13 2 8 0 0Z" transform="translate({boat - 7 * u} {h - 63 * u}) scale({u})" fill="#0b0c0e" />
<path d={ground(w, h, wave(h - 48 * u, 4 * u, 2.5, 1.4))} fill="#2b86dc" />
<path d={ground(w, h, wave(h - 33 * u, 5 * u, 2, 3))} fill="#145ba8" />
<path d={ground(w, h, wave(h - 17 * u, 5 * u, 1.6, 0.4))} fill="#0b2d55" />
