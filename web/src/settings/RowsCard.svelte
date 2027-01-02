<script lang="ts">
  import type { Snippet } from 'svelte'
  import { marked, type Findable } from './finding.svelte'
  import { shows } from './groups'

  type Props = {
    title?: string
    /** Its name for who does not see it, where it draws no title. */
    label?: string
    action?: Snippet
    /** What the search of the settings knows it by. */
    name?: Findable
    /** The address asks for this card. */
    wanted?: boolean
    /** One `li` for each row. */
    children: Snippet
    /** Under the rows. */
    after?: Snippet
  }
  let { title, label, action, name, wanted = false, children, after }: Props = $props()

  const id = $props.id()
</script>

<!-- A card of the drawing: a title with no icon over rows parted by a line. -->
<section
  class="surface flex flex-none flex-col rounded-3xl px-4.5 py-1"
  aria-labelledby={title ? id : undefined}
  aria-label={title ? undefined : label}
  tabindex="-1"
  {@attach shows(wanted)}
  {@attach (card) => (name ? marked(name)(card) : undefined)}
>
  {#if title}
    <div class="flex min-h-11 items-center gap-3 border-b border-line">
      <h2 class="min-w-0 flex-1 text-16 font-semibold" {id}>{title}</h2>
      {@render action?.()}
    </div>
  {/if}
  <ul class="flex flex-col divide-y divide-line *:min-h-15">{@render children()}</ul>
  {@render after?.()}
</section>
