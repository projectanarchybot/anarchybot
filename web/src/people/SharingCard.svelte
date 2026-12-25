<script lang="ts">
  import { useApp } from '../lib/app.svelte'
  import { Asking } from '../lib/asking.svelte'
  import type { Share } from '../lib/protocol'
  import { why } from '../lib/refusal'
  import { t } from '../lib/page-texts'
  import Alert from '../ui/Alert.svelte'
  import Icon from '../ui/Icon.svelte'
  import IconTile from '../ui/IconTile.svelte'
  import { more } from '../ui/moreIcons'
  import SwitchLine from '../ui/SwitchLine.svelte'

  const DIVIDED = [
    ['shopping', 'shoppingBasket', 'violet'],
    ['calendar', 'calendar', 'red'],
    ['bills', more.receipt, 'green'],
    ['spending', 'wallet', 'orange'],
  ] as const

  const app = useApp()
  const asking = new Asking()
  const id = $props.id()

  let divided = $state.raw<Share[]>()

  app.ask({ type: 'shares' }).then(
    (told) => (divided = told),
    (error: unknown) => (asking.failure = why(error)),
  )

  function divide(share: Share, on: boolean) {
    void asking.inTurn([share, on], async () => (divided = await app.ask({ type: 'setShare', share, on })))
  }
</script>

<!-- What the person asking divides with who lives with them. -->
<section class="card flex-none gap-1! rounded-3xl! p-5!" aria-labelledby="{id}-title">
  <header class="flex items-center gap-3 pb-2">
    <IconTile icon="users" tone="violet" />
    <h2 class="text-16 font-semibold" id="{id}-title">{t.divides.title}</h2>
  </header>
  {#if asking.failure}<Alert>{asking.failure}</Alert>{/if}
  {#each DIVIDED as [share, icon, tone] (share)}
    {const on = $derived(divided?.includes(share) ?? false)}
    <!-- What of a calendar is of the house is only what is marked so, on or off. -->
    <SwitchLine
      roomy
      name={t.divides[share].name}
      help={on || share === 'calendar' ? t.divides[share].on : t.divides.alone}
      disabled={!divided}
      get={() => on}
      set={(next) => divide(share, next)}
    >
      {#snippet lead()}<IconTile {icon} {tone} />{/snippet}
    </SwitchLine>
  {/each}
  <p class="mt-2 flex items-start gap-3 border-t border-line pt-3.5 text-13 text-muted">
    <Icon name={more.lock} size={18} class="flex-none" />{t.divides.never}
  </p>
</section>
