<script lang="ts">
  import { withUnit } from './values'

  type Props = { title: string; unit?: string; points: [string, number][]; small?: boolean }
  let { title, unit, points, small = false }: Props = $props()

  const height = $derived(small ? 128 : 176)
  const most = $derived(Math.max(...points.map(([, value]) => value), 0))
  const wide = $derived(small ? 34 : 56)
  /** The room of a bar, under its value and over its name. */
  const room = $derived(height - 48)
  const said = $derived(`${title}: ${points.map(([name, value]) => `${name} ${withUnit(value, unit)}`).join(', ')}`)
</script>

<!-- Bars drawn here, of numbers alone. Many of them share the width, and a few keep their own. -->
<svg class="block w-full" {height} role="img" aria-label={said}>
  {#each points as [name, value], at (at)}
    {const tall = $derived(most === 0 ? 0 : Math.max((value / most) * room, 2))}
    {const top = $derived(height - 24 - tall)}
    <svg x="{(at * 100) / points.length}%" width="{100 / points.length}%" {height} overflow="visible">
      {#if points.length > 6}
        <rect class="fill-blue" x="18%" y={top} width="64%" height={tall} rx={small ? 7 : 8} />
      {:else}
        <rect class="fill-blue" x="50%" y={top} width={wide} height={tall} rx={small ? 7 : 8} transform="translate({-wide / 2})" />
      {/if}
      <text class="fill-ink text-13 font-semibold" x="50%" y={top - 7} text-anchor="middle">{withUnit(value, unit)}</text>
      <text class="fill-muted text-13" x="50%" y={height - 5} text-anchor="middle">{name}</text>
    </svg>
  {/each}
</svg>
