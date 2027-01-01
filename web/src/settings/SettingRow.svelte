<script lang="ts">
  import type { Snippet } from 'svelte'
  import { marked, type Findable } from './finding.svelte'

  type Props = {
    title: string
    note?: string
    /** What the search of the settings knows it by, where that is the row and not its card. */
    name?: Findable
    end: Snippet
    /** Across the whole width, under all of it. */
    children?: Snippet
  }
  let { title, note, name, end, children }: Props = $props()

  const id = $props.id()
</script>

<!-- One thing of a card that holds several, which a screen reader can still jump to. -->
<li class="grid items-center py-2">
  <section class="flex flex-col gap-2" aria-labelledby={id} tabindex="-1" {@attach (row) => (name ? marked(name)(row) : undefined)}>
    <div class="flex flex-wrap items-center gap-x-3 gap-y-2">
      <div class="min-w-0 flex-1">
        <h2 class="font-medium" {id}>{title}</h2>
        {#if note}<p class="text-13 text-muted">{note}</p>{/if}
      </div>
      {@render end()}
    </div>
    {@render children?.()}
  </section>
</li>
