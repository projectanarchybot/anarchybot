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
  import Button from '../ui/Button.svelte'
  import IconTile from '../ui/IconTile.svelte'
  import { more } from '../ui/moreIcons'
  import Spinner from '../ui/Spinner.svelte'
  import Tag from '../ui/Tag.svelte'
  import Window from '../ui/Window.svelte'
  import AccountDialogs from './AccountDialogs.svelte'
  import { Accounting } from './accounting.svelte'
  import FromAnywhere from './FromAnywhere.svelte'
  import PlaceRow from './PlaceRow.svelte'

  type Props = { wanted: boolean }
  let { wanted }: Props = $props()

  const app = useApp()
  const computer = $derived(computerSaid(app.workspace))

  let places = $state.raw<Places>()
  let lockOpen = $state(false)

  const asking = new Asking()
  const accounting = new Accounting({ app, places: () => places, keep: (heard) => (places = heard) })
  // Another number means the account changed: what the card shows is asked again.
  const rev = $derived(app.workspace?.anywhere?.rev)
  $effect(() => {
    void rev
    untrack(() => void asking.run(async () => (places = await app.ask({ type: 'places' }))))
  })

  /** The certificate, only while it is not being replaced. */
  const lock = $derived.by(() => {
    const { days, problem } = places?.certificate ?? {}
    return problem === undefined ? undefined : { days, problem }
  })
  const account = $derived(places?.account)
</script>

{#snippet lockRow(found: NonNullable<typeof lock>)}
  <PlaceRow title={found.days === undefined ? t.places.noLock : t.places.lockEnds(found.days)} detail={t.places.lock[found.problem].row}>
    {#snippet start()}<IconTile icon={more.warning} tone="orange" size={24} />{/snippet}
    {#snippet end()}<Button class="h-11 px-4" onclick={() => (lockOpen = true)}>{t.places.see}</Button>{/snippet}
  </PlaceRow>
{/snippet}

<!-- Shown once it has its size, or the bottom of it stays out of sight. -->
<SettingsCard group="lugar" wanted={wanted && (places !== undefined || asking.failure !== undefined)}>
  {#if asking.failure}<Alert>{asking.failure}</Alert>{/if}
  {#if accounting.asking.failure && !accounting.open}<Alert>{accounting.asking.failure}</Alert>{/if}
  {#if account?.strange}<Alert>{t.places.strangeNote(computer.this)}</Alert>{/if}
  {#if !places}
    {#if asking.busy}<Spinner label={t.settingsPage.loading} />{/if}
  {:else if account}
    <FromAnywhere {account} {accounting}>
      {#if lock}{@render lockRow(lock)}{/if}
    </FromAnywhere>
  {:else}
    <!-- With no service of accounts, only what was said when the program started. -->
    <ul class="flex flex-col gap-3">
      <PlaceRow title={capitalized(computer.in)} detail={places.local}>
        {#snippet start()}<IconTile icon={more.monitor} tone="green" />{/snippet}
        {#snippet end()}<Tag tone="green">{t.places.on}</Tag>{/snippet}
      </PlaceRow>
      {#if lock}
        {@render lockRow(lock)}
      {:else if places.own}
        <PlaceRow title={t.places.own} detail={places.own}>
          {#snippet start()}<IconTile icon={more.server} tone="orange" />{/snippet}
          {#snippet end()}<Tag tone="green">{t.places.on}</Tag>{/snippet}
        </PlaceRow>
      {/if}
    </ul>
    {#if lock}<p class="text-13 text-muted">{t.places.workingNote}</p>{/if}
  {/if}
</SettingsCard>

<AccountDialogs {accounting} />
{#if lockOpen && lock}
  <Window title={t.places.lockTitle} onclose={() => (lockOpen = false)}>
    <p class="text-15 leading-[22px] text-muted">{t.places.lock[lock.problem].what}</p>
    {#snippet actions()}
      <Button look="quiet" onclick={() => (lockOpen = false)}>{t.close}</Button>
    {/snippet}
  </Window>
{/if}
