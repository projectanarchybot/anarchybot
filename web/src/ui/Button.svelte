<script lang="ts">
  import type { Snippet } from 'svelte'

  type Props = {
    look?: 'outline' | 'quiet'
    class?: string
    /** Still reachable and read aloud, but pressing it does nothing. */
    inert?: boolean
    onclick: () => void
    children: Snippet
  }
  let { look = 'outline', class: extra = 'h-10 px-4.5', inert = false, onclick, children }: Props = $props()
</script>

<button
  type="button"
  class={['shrink-0 rounded-full font-medium', look === 'outline' ? 'surface' : 'text-muted', extra]}
  aria-disabled={inert}
  onclick={() => !inert && onclick()}
>
  {@render children()}
</button>
