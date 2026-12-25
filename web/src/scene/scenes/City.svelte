<script module lang="ts">
  import { LIGHT_INK, type Look } from '../scenes'

  export const look = (night: boolean): Look => ({
    sky: night ? ['#090b16', '#2b2c5c'] : ['#3b3f78', '#e58a6b'],
    menu: '#151827',
    ink: LIGHT_INK,
  })

  /** Each building: where it starts and how wide, in parts of the width, and how tall. */
  const BLOCKS = [
    [0, 0.12, 62],
    [0.11, 0.1, 88],
    [0.2, 0.13, 54],
    [0.32, 0.1, 104],
    [0.41, 0.14, 70],
    [0.54, 0.1, 92],
    [0.63, 0.13, 58],
    [0.75, 0.11, 110],
    [0.85, 0.16, 74],
  ] as const

  /** A building with the two round corners of its top. */
  const tower = (x: number, y: number, wide: number, tall: number, r: number) =>
    `M${x} ${y + tall}V${y + r}Q${x} ${y} ${x + r} ${y}H${x + wide - r}Q${x + wide} ${y} ${x + wide} ${y + r}V${y + tall}Z`
</script>

<script lang="ts">
  import type { SceneProps } from '../scenes'
  import Stars from '../Stars.svelte'

  let { w, h, u, night }: SceneProps = $props()

  const near = $derived(
    BLOCKS.map(([at, wide, tall], i) => {
      const width = w * (wide - 0.015)
      const height = tall * 0.72 * u
      const floors = Math.floor((height - 10 * u) / (13 * u))
      // Only some windows are lit, a different few in each building.
      const lit = Array.from({ length: Math.max(0, floors) * 3 }, (_, one) => one)
        .filter((one) => (one * 7 + i) % 5 < 2)
        .map((one) => ({ x: width * (0.17 + (one % 3) * 0.26), y: 9 * u + Math.floor(one / 3) * 13 * u, color: (one + i) % 3 ? '#ffd86b' : '#ffb27a' }))
      return { x: w * at, y: h - 8 * u - height, width, height, lit, color: i % 2 ? '#1d2036' : '#272b47' }
    }),
  )
</script>

<Stars {w} h={h * 0.45} n={18} {u} from={56} />
<circle cx={w * 0.64} cy={h - 100 * u} r={15 * u} fill="#f8ebc8" />
{#each BLOCKS as [at, wide, tall] (at)}
  <path d={tower(w * (at - 0.04), h - (tall + 14) * u, w * wide, (tall + 14) * u, 5 * u)} fill={night ? '#232548' : '#4a4a86'} />
{/each}
{#each near as block (block.x)}
  <path d={tower(block.x, block.y, block.width, block.height, 6 * u)} fill={block.color} />
  {#each block.lit as light, i (i)}
    <rect x={block.x + light.x} y={block.y + light.y} width={block.width * 0.14} height={5.5 * u} rx={1.5 * u} fill={light.color} />
  {/each}
{/each}
<rect x="0" y={h - 12 * u} width={w} height={12 * u} fill="#151827" />
