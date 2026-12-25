<script lang="ts">
  import type { Snippet } from 'svelte'
  import { useApp } from '../lib/app.svelte'
  import Face from '../ui/Face.svelte'
  import BotShadow from './BotShadow.svelte'

  /** `letter` is the plain circle of the menu, which stays for who chose no photo and no colour. */
  type Props = { name: string; size: number; letter: Snippet; wave?: boolean }
  let { name, size, letter, wave = false }: Props = $props()

  /** Six lobes, soft: a circle that rises and falls. */
  const WAVE = `M${Array.from({ length: 60 }, (_, step) => {
    const at = (step / 60) * 2 * Math.PI
    const out = 17.6 + 2.4 * Math.cos(6 * at)
    return `${(20 + out * Math.cos(at)).toFixed(2)} ${(20 + out * Math.sin(at)).toFixed(2)}`
  }).join('L')}Z`

  const app = useApp()
  const face = $derived(app.faceOf())
  const src = $derived(face && app.faceAddress(face))
</script>

<span class="relative flex flex-none">
  {#if wave}
    <BotShadow shape={WAVE} color="var(--initial-{face?.color ?? 'pink'})" state={app.requestsWaiting > 0 ? 'waiting' : 'resting'} person />
  {/if}
  <span class="relative flex">
    {#if src || face?.color}
      <Face {name} color={face?.color} {src} {size} />
    {:else}
      {@render letter()}
    {/if}
  </span>
</span>
