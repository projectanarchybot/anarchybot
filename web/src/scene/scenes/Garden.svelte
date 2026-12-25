<script module lang="ts">
  import { DARK_INK, LIGHT_INK, type Look } from '../scenes'

  export const look = (night: boolean): Look => ({
    sky: night ? ['#16233f', '#2c4a55'] : ['#cfe8ff', '#fdf3dc'],
    menu: '#2a1e46',
    ink: night ? LIGHT_INK : DARK_INK,
  })

  /** Where each flower stands: how far across and from the bottom, how tall, and how big its head. */
  const BEDS = [
    { at: 0.12, up: 24, tall: 34, size: 30, color: 'pink' },
    { at: 0.33, up: 22, tall: 24, size: 25, color: 'yellow' },
    { at: 0.55, up: 22, tall: 40, size: 33, color: 'violet' },
    { at: 0.76, up: 22, tall: 24, size: 27, color: 'orange' },
    { at: 0.93, up: 24, tall: 36, size: 29, color: 'blue' },
  ] as const
</script>

<script lang="ts">
  import { useApp } from '../../lib/app.svelte'
  import { listedBots } from '../../lib/arranged'
  import Bot from '../../ui/Bot.svelte'
  import Cloud from '../Cloud.svelte'
  import type { SceneProps } from '../scenes'
  import { ground, wave } from '../shapes'

  let { w, h, u, night }: SceneProps = $props()

  const app = useApp()
  const bots = $derived(listedBots(app.workspace?.agents ?? [], app.order, app.assistantId))
  /** The person's own bots as flowers; with none yet, flowers without a face. */
  const flowers = $derived(
    BEDS.slice(0, bots.length || BEDS.length).map((bed, i) => {
      const bot = bots[i]
      const size = bed.size * u
      const top = h - (bed.up + bed.tall) * u
      return { x: w * bed.at, top, size, tall: bed.tall * u, bot, color: bed.color }
    }),
  )
</script>

<circle cx={w * 0.78} cy={h - 104 * u} r={21 * u} fill={night ? '#f3f0e2' : '#ffc94d'} />
<Cloud x={w * 0.16} y={h - 97 * u} k={0.75 * u} fill={night ? '#3a5563' : '#fff'} />
<path d={ground(w, h, wave(h - 58 * u, 9 * u, 1.1, 0.6))} fill="#5db783" />
<path d={ground(w, h, wave(h - 40 * u, 7 * u, 1.4, 2.4))} fill="#238a5b" />
{#each flowers as flower, i (i)}
  <rect x={flower.x - flower.size * 0.04} y={flower.top} width={flower.size * 0.08} height={flower.tall} rx="2" fill="#0e5a3a" />
  <path d="M0 8C2 2 8 0 14 0C13 6 8 9 0 8Z" transform="translate({flower.x} {flower.top + flower.tall * 0.58}) scale({flower.size / 26})" fill="#0e5a3a" />
  <foreignObject x={flower.x - flower.size / 2} y={flower.top - flower.size * 0.55} width={flower.size} height={flower.size}>
    {#if flower.bot}
      <Bot agent={flower.bot} size={flower.size} state={app.stateOf(flower.bot.id)} still />
    {:else}
      <span class="block" style:color="var(--{flower.color})"><Bot agent={{ shape: 'petals', color: flower.color }} size={flower.size} bare /></span>
    {/if}
  </foreignObject>
{/each}
<path d={ground(w, h, wave(h - 20 * u, 4 * u, 2, 1))} fill="#2a1e46" />
