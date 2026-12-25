<!-- The rows of a thread in their groups. Each box is not there at all until the conversation is long: see LongKeeping. -->
<script lang="ts" generics="Row">
  import type { Snippet } from 'svelte'
  import { grouped } from '../lib/thread'

  type Props = {
    rows: Row[]
    /** The group a row is of, and what tells it from the others. */
    groupOf: (row: Row) => number | undefined
    keyOf: (row: Row) => string
    row: Snippet<[Row]>
  }
  let { rows, groupOf, keyOf, row }: Props = $props()

  const groups = $derived(grouped(rows, groupOf))
</script>

{#each groups as group, at (group.id)}
  <!-- Until it is drawn, a box takes the room its rows usually do. -->
  <div class="thread-group contents" data-end={at === groups.length - 1 ? '' : undefined} style:contain-intrinsic-size="auto {group.rows.length * 96}px">
    {#each group.rows as one (keyOf(one))}
      {@render row(one)}
    {/each}
  </div>
{/each}
