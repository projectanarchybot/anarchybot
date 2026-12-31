<script lang="ts">
  import type { HTMLButtonAttributes } from 'svelte/elements'

  const LOOKS = {
    outline: 'surface',
    quiet: 'text-muted',
    strong: 'bg-strong text-on-strong',
    /** On the dark of the island of a call. */
    light: 'bg-white text-[#101214]',
    island: 'bg-pill-field text-white',
    /** The same place, for what only takes something back. */
    outlineDark: 'border border-white/80 text-white',
    danger: 'bg-red-soft text-red-ink',
  }

  type Props = HTMLButtonAttributes & {
    look?: keyof typeof LOOKS
    /** Still reachable and read aloud, but pressing it does nothing. */
    inert?: boolean
  }
  let { look = 'outline', class: extra = 'h-10 px-4.5', inert = false, type = 'button', onclick, children, ...rest }: Props = $props()
</script>

<!-- A button that neither does something nor sends a form leads to what does not exist yet. -->
<button
  {type}
  class={['shrink-0 rounded-full font-medium disabled:opacity-60', LOOKS[look], extra]}
  aria-disabled={inert}
  disabled={!onclick && type !== 'submit'}
  onclick={(event) => !inert && onclick?.(event)}
  {...rest}
>
  {@render children?.()}
</button>
