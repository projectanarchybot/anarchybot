<script lang="ts">
  import type { ScenePart } from './scenes'

  /** `sky` paints behind the things of the scene; without it they stand on the colour of the menu. */
  type Props = { part: ScenePart; w: number; h: number; u?: number; night: boolean; sky?: boolean }
  let { part, w, h, u = 1, night, sky = true }: Props = $props()

  const id = $props.id()
  const stops = $derived(part.look(night).sky)
</script>

<svg class="block size-full" viewBox="0 0 {w} {h}" preserveAspectRatio="xMidYMax slice" aria-hidden="true">
  {#if sky}
    <linearGradient {id} x2="0" y2="1">
      <stop offset="0" stop-color={stops[0]} />
      <stop offset="1" stop-color={stops[1]} />
    </linearGradient>
    <rect width={w} height={h} fill="url(#{id})" />
  {/if}
  <part.default {w} {h} {u} {night} />
</svg>
