<script lang="ts">
  import { untrack } from 'svelte'
  import AccountDialogs from '../anywhere/AccountDialogs.svelte'
  import { Accounting } from '../anywhere/accounting.svelte'
  import EntryCard from '../entering/EntryCard.svelte'
  import { useApp } from '../lib/app.svelte'
  import { Asking } from '../lib/asking.svelte'
  import { computerSaid } from '../lib/computer'
  import { t } from '../lib/page-texts'
  import type { Places } from '../lib/protocol'
  import Alert from '../ui/Alert.svelte'
  import Button from '../ui/Button.svelte'

  /** The first thing asked of a new server, on its own computer: the account. `onskip` goes on without one. */
  let { onskip }: { onskip: () => void } = $props()

  const app = useApp()
  const computer = $derived(computerSaid(app.workspace))

  let places = $state.raw<Places>()
  const accounting = new Accounting({ app, places: () => places, keep: (heard) => (places = heard) })
  const looking = new Asking()

  // Another number means the account changed, as when the internet came back.
  const rev = $derived(app.workspace?.anywhere?.rev)
  $effect(() => {
    void rev
    untrack(() => void looking.run(async () => (places = await app.ask({ type: 'places' }))))
  })

  const trouble = $derived(places?.account?.trouble)
  const failure = $derived(accounting.asking.failure ?? looking.failure)
</script>

<EntryCard title={t.places.enterTitle} ask={t.places.enterNote} onsubmit={() => accounting.join()}>
  {#if failure && !accounting.open}<Alert>{failure}</Alert>{/if}
  <!-- It is tried again by itself, and nobody is kept here meanwhile. -->
  {#if trouble && accounting.going}
    <Alert>{t.places.accountTrouble(computer)[trouble]}</Alert>
    <Button
      look="quiet"
      class="h-13"
      onclick={() => {
        accounting.notNow()
        onskip()
      }}>{t.places.notNow}</Button
    >
  {:else}
    <Button look="strong" type="submit" class="h-13 text-16" aria-busy={accounting.asking.busy || accounting.going}>{t.places.enter}</Button>
  {/if}
</EntryCard>
<AccountDialogs {accounting} />
