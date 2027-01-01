<script lang="ts">
  import type { Snippet } from 'svelte'

  /** Two columns of cards where there is room for them, and one where there is not. */
  let { first, second }: { first: Snippet; second: Snippet } = $props()
</script>

<div class="grid items-start gap-3.5 wide:grid-cols-2">
  <div class="flex min-w-0 flex-col gap-3.5">{@render first()}</div>
  <div class="flex min-w-0 flex-col gap-3.5">{@render second()}</div>
</div>
