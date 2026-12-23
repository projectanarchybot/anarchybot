<script lang="ts" generics="One extends { id: string }">
  import type { Snippet } from 'svelte'
  import { SvelteMap } from 'svelte/reactivity'

  type Props = {
    items: One[]
    /** Said by screen readers as the name of the list. */
    label: string
    /** Room under each row, in pixels. */
    gap: number
    row: Snippet<[One]>
    /** Under the last row. */
    after?: Snippet
  }
  let { items, label, gap, row, after }: Props = $props()

  /** The height taken for a row not yet drawn, and how far past what is seen rows are drawn. */
  const GUESS = 120
  const BEYOND = 400

  let top = $state(0)
  let height = $state(0)
  const heights = new SvelteMap<string, number>()

  /** Where each row begins, and where the last one ends. */
  const offsets = $derived.by(() => {
    const at = [0]
    for (const item of items) at.push(at[at.length - 1]! + (heights.get(item.id) ?? GUESS))
    return at
  })
  const first = $derived(Math.max(0, offsets.findIndex((end) => end >= top - BEYOND) - 1))
  const past = $derived(offsets.findIndex((start) => start > top + (height || 8 * GUESS) + BEYOND))
  const last = $derived(past < 0 ? items.length : past)
</script>

<!-- Only what is seen is drawn, so that hundreds of rows scroll as a few do. -->
<div class="-m-0.5 min-h-0 flex-1 overflow-y-auto p-0.5" bind:clientHeight={height} onscroll={(event) => (top = event.currentTarget.scrollTop)}>
  <ul aria-label={label} style:padding-top="{offsets[first]}px" style:padding-bottom="{offsets[items.length]! - offsets[last]!}px">
    {#each items.slice(first, last) as item, index (item.id)}
      <li
        style:padding-bottom="{gap}px"
        aria-setsize={items.length}
        aria-posinset={first + index + 1}
        bind:offsetHeight={null, (measured) => measured && heights.set(item.id, measured)}
      >
        {@render row(item)}
      </li>
    {/each}
  </ul>
  {@render after?.()}
</div>
