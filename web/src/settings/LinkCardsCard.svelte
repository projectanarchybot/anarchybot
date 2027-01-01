<script lang="ts">
  import { useApp } from '../lib/app.svelte'
  import { Asking } from '../lib/asking.svelte'
  import { t } from '../lib/page-texts'
  import Alert from '../ui/Alert.svelte'
  import SwitchLine from '../ui/SwitchLine.svelte'

  /** Whether the links the bots send show their titles. */
  let { on }: { on: boolean } = $props()

  const app = useApp()
  const asking = new Asking()
</script>

<section class="card flex-none gap-2!">
  <SwitchLine
    name={t.conversing.cards}
    help={t.conversing.cardsNote}
    largerHelp
    get={() => on}
    set={(next) => void asking.inTurn(next, () => app.change({ type: 'setLinkCards', on: next }))}
  />
  {#if asking.failure}<Alert>{asking.failure}</Alert>{/if}
</section>
