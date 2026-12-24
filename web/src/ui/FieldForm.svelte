<script lang="ts">
  import type { Snippet } from 'svelte'

  /** The box one writes in, with what goes before and after the words. */
  let { onsend, hidden = false, children }: { onsend: () => void; hidden?: boolean; children: Snippet } = $props()
</script>

<form
  class={[hidden ? 'hidden' : 'flex', 'relative min-h-16 items-end gap-2.5 rounded-[32px] bg-card p-2.5 shadow-[0_6px_20px_#0000000f] outline-1 -outline-offset-1 outline-outline focus-within:outline-2 focus-within:-outline-offset-2 focus-within:outline-blue max-mid:gap-1.5']}
  onsubmit={(event) => {
    event.preventDefault()
    onsend()
  }}
>
  {@render children()}
</form>
