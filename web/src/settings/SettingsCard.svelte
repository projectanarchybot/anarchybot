<script lang="ts">
  import type { Snippet } from 'svelte'
  import { narrow } from '../lib/app.svelte'
  import type { SettingsGroup } from '../lib/route'
  import { t } from '../lib/page-texts'
  import IconTile from '../ui/IconTile.svelte'
  import type { IconName } from '../ui/icons'
  import { groupLooks } from './groups'

  type Props = {
    group: SettingsGroup | 'tema' | 'idioma'
    action?: Snippet
    children: Snippet
    /** The address asks for this card. */
    wanted?: boolean
  }
  let { group, action, children, wanted = false }: Props = $props()

  const id = $props.id()
  // Theme and language stay in the list of groups, so they keep their names there.
  const alone = $derived(narrow.current && group !== 'tema' && group !== 'idioma')
  const look: { icon: IconName; tone: 'blue' | 'violet' | 'green' | 'orange' } = $derived(groupLooks[group])

  function show(card: HTMLElement) {
    if (!wanted || narrow.current) return
    card.scrollIntoView({ block: 'nearest' })
    card.focus({ preventScroll: true })
  }
</script>

<!-- On a phone, a group alone on its screen is already named by it, and the list has no room for icons here. -->
<section class="card flex-none gap-3! rounded-3xl! p-5!" aria-labelledby={id} tabindex="-1" {@attach show}>
  <div class={['flex items-center gap-3', alone && 'justify-end']}>
    {#if !narrow.current}<IconTile {...look} />{/if}
    <h2 class={['min-w-0 flex-1 text-16 font-semibold', alone && 'sr-only']} {id}>{t.settingsPage.groups[group]}</h2>
    {@render action?.()}
  </div>
  {@render children()}
</section>
