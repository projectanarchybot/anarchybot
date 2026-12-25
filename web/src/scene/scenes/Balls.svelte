<script module lang="ts">
  import { DARK_INK, LIGHT_INK, type Look } from '../scenes'

  export const look = (night: boolean): Look => ({
    sky: night ? ['#1f2327', '#1f2327'] : ['#ffe7b8', '#fff6e2'],
    menu: '#101214',
    ink: night ? LIGHT_INK : DARK_INK,
  })

  /** The five of the logo: how far across and from the bottom, how big and what colour. */
  const BALLS = [
    { at: 0.08, up: 24, r: 54, color: 'violet' },
    { at: 0.94, up: 18, r: 62, color: 'green' },
    { at: 0.33, up: 74, r: 34, color: 'blue' },
    { at: 0.66, up: 80, r: 30, color: 'pink' },
    { at: 0.52, up: 8, r: 52, color: 'orange' },
  ]
</script>

<script lang="ts">
  import type { SceneProps } from '../scenes'
  import { ground, wave } from '../shapes'

  let { w, h, u }: SceneProps = $props()
</script>

{#each BALLS as ball (ball.color)}
  <circle cx={w * ball.at} cy={h - ball.up * u} r={ball.r * u} fill="var(--{ball.color})" />
{/each}
<path d={ground(w, h, wave(h - 12 * u, 6 * u, 1, 0.5))} fill="#101214" />
