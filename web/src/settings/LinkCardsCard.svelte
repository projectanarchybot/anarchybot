<script lang="ts">
  import { narrow, useApp } from '../lib/app.svelte'
  import { Asking } from '../lib/asking.svelte'
  import { t } from '../lib/page-texts'
  import Alert from '../ui/Alert.svelte'
  import SwitchLine from '../ui/SwitchLine.svelte'

  /** Whether the links the bots send show their titles. */
  let { on }: { on: boolean } = $props()

  const app = useApp()
  const asking = new Asking()
</script>

<li class="grid items-center py-2">
  <SwitchLine
    name={t.conversing.cards}
    help={narrow.current ? t.conversing.cardsShort : t.conversing.cardsNote}
    largerHelp
    get={() => on}
    set={(next) => void asking.inTurn(next, () => app.change({ type: 'setLinkCards', on: next }))}
  />
  {#if asking.failure}<Alert>{asking.failure}</Alert>{/if}
</li>
