<script lang="ts">
  type Props = { added: number; removed: number }
  let { added, removed }: Props = $props()

  const CELLS = 5
  const green = $derived.by(() => {
    const total = added + removed
    if (total === 0) return 0
    const share = Math.round((added / total) * CELLS)
    // One line is little, but it is there: neither side disappears when it has something.
    return Math.min(removed > 0 ? CELLS - 1 : CELLS, Math.max(added > 0 ? 1 : 0, share))
  })
</script>

<span class="flex h-3 w-15 flex-none gap-[3px]" aria-hidden="true">
  {#each { length: CELLS }, index (index)}
    <span class={['flex-1 rounded-[2px]', index < green ? 'bg-green' : 'bg-red']}></span>
  {/each}
</span>
