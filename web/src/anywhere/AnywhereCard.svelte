<script lang="ts">
  import { computerSaid } from '../lib/computer'
  import { capitalized } from '../lib/page-format'
  import { untrack } from 'svelte'
  import { useApp } from '../lib/app.svelte'
  import { Asking } from '../lib/asking.svelte'
  import { t } from '../lib/page-texts'
  import type { Places } from '../lib/protocol'
  import SettingsCard from '../settings/SettingsCard.svelte'
  import Alert from '../ui/Alert.svelte'
  import IconTile from '../ui/IconTile.svelte'
  import { more } from '../ui/moreIcons'
  import Spinner from '../ui/Spinner.svelte'
  import Tag from '../ui/Tag.svelte'
  import AccountDialogs from './AccountDialogs.svelte'
  import { Accounting } from './accounting.svelte'
  import FromAnywhere from './FromAnywhere.svelte'
  import PlaceRow from './PlaceRow.svelte'

  type Props = { wanted: boolean }
  let { wanted }: Props = $props()

  const app = useApp()
  const computer = $derived(computerSaid(app.workspace))

  let places = $state.raw<Places>()

  const asking = new Asking()
  const accounting = new Accounting({ app, places: () => places, keep: (heard) => (places = heard) })
  // Another number means the account changed: what the card shows is asked again.
  const rev = $derived(app.workspace?.anywhere?.rev)
  $effect(() => {
    void rev
    untrack(() => void asking.run(async () => (places = await app.ask({ type: 'places' }))))
  })

  const account = $derived(places?.account)
</script>

<!-- Shown once it has its size, or the bottom of it stays out of sight. -->
<SettingsCard group="lugar" wanted={wanted && (places !== undefined || asking.failure !== undefined)}>
  {#if asking.failure}<Alert>{asking.failure}</Alert>{/if}
  {#if accounting.asking.failure && !accounting.open}<Alert>{accounting.asking.failure}</Alert>{/if}
  {#if account?.strange}<Alert>{t.places.strangeNote(computer.this)}</Alert>{/if}
  {#if !places}
    {#if asking.busy}<Spinner label={t.settingsPage.loading} />{/if}
  {:else if account}
    <FromAnywhere {account} {accounting} />
  {:else}
    <!-- With no service of accounts, only this computer. -->
    <ul class="flex flex-col gap-3">
      <PlaceRow title={capitalized(computer.in)} detail={places.local}>
        {#snippet start()}<IconTile icon={more.monitor} tone="green" />{/snippet}
        {#snippet end()}<Tag tone="green">{t.places.on}</Tag>{/snippet}
      </PlaceRow>
    </ul>
  {/if}
</SettingsCard>

<AccountDialogs {accounting} />
