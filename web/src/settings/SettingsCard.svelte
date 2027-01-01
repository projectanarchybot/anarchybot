<script lang="ts">
  import type { Snippet } from 'svelte'
  import { narrow } from '../lib/app.svelte'
  import { t } from '../lib/page-texts'
  import IconTile from '../ui/IconTile.svelte'
  import { marked } from './finding.svelte'
  import { groupLooks, shows, type CardName, type Look } from './groups'

  type Props = {
    group: CardName
    action?: Snippet
    children: Snippet
    /** The address asks for this card. */
    wanted?: boolean
    /** In place of the name of the group: what the card is about has a name of its own. */
    title?: string
    /** One line under the name. */
    note?: string
    /** Drawn in place of the icon of the group, on a phone too. */
    lead?: Snippet
    /** As drawn where the title has no icon. */
    plain?: boolean
  }
  let { group, action, children, wanted = false, title, note, lead, plain = false }: Props = $props()

  const id = $props.id()
  const look: Look = $derived(groupLooks[group])
</script>

<!-- A phone has no room for the icon. -->
<section class="card flex-none gap-3! rounded-3xl! p-5!" aria-labelledby={id} tabindex="-1" {@attach shows(wanted)} {@attach marked(group)}>
  <div class="flex items-center gap-3">
    {#if lead}{@render lead()}{:else if !plain && !narrow.current}<IconTile {...look} />{/if}
    <div class="min-w-0 flex-1">
      <h2 class="text-16 font-semibold" {id}>{title ?? t.settingsPage.groups[group]}</h2>
      {#if note}<p class="text-13 text-muted">{note}</p>{/if}
    </div>
    {@render action?.()}
  </div>
  {@render children()}
</section>
