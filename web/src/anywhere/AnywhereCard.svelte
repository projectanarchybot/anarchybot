<script lang="ts">
  import { computerSaid } from '../lib/computer'
  import { capitalized } from '../lib/page-format'
  import { untrack } from 'svelte'
  import { useApp } from '../lib/app.svelte'
  import { t } from '../lib/page-texts'
  import type { Places } from '../lib/protocol'
  import SettingsCard from '../settings/SettingsCard.svelte'
  import Alert from '../ui/Alert.svelte'
  import Button from '../ui/Button.svelte'
  import CopyButton from '../ui/CopyButton.svelte'
  import IconTile from '../ui/IconTile.svelte'
  import { more } from '../ui/moreIcons'
  import Spinner from '../ui/Spinner.svelte'
  import Switch from '../ui/Switch.svelte'
  import Tag from '../ui/Tag.svelte'
  import Window from '../ui/Window.svelte'
  import AccountDialogs from './AccountDialogs.svelte'
  import { Accounting } from './accounting.svelte'
  import FromAnywhere from './FromAnywhere.svelte'
  import PairDialog from './PairDialog.svelte'
  import PlaceRow from './PlaceRow.svelte'
  import ServerDialog from './ServerDialog.svelte'
  import SwitchDialogs from './SwitchDialogs.svelte'
  import { Switching } from './switching.svelte'

  type Props = { wanted: boolean }
  let { wanted }: Props = $props()

  const app = useApp()
  const computer = $derived(computerSaid(app.workspace))

  let places = $state.raw<Places>()
  let open = $state<'lock' | 'server' | 'pair'>()

  const kept = { app, places: () => places, keep: (heard: Places) => (places = heard) }
  const switching = new Switching(kept)
  const accounting = new Accounting(kept)
  const asking = switching.asking
  // Another number means the account changed: what the card shows is asked again.
  const rev = $derived(app.workspace?.anywhere?.rev)
  $effect(() => {
    void rev
    untrack(() => void switching.look())
  })

  const network = $derived(places?.private)
  const house = $derived(places?.network)
  /** The certificate, only while it is not being replaced. */
  const lock = $derived.by(() => {
    const { days, problem } = places?.certificate ?? {}
    return problem === undefined ? undefined : { days, problem }
  })
  const trouble = $derived(network?.on ? network.trouble : undefined)
  const account = $derived(places?.account)

  /** The switch only moves once it is done: turning it on waits for the code. */
  function turnHouse(event: MouseEvent) {
    event.preventDefault()
    switching.turn('house', !house?.on)
  }
</script>

{#snippet see(press: () => void)}
  <Button class="h-11 px-4" onclick={press}>{t.places.see}</Button>
{/snippet}

<!-- Of the private network. -->
{#snippet off()}
  <Button look="quiet" class="ml-auto h-11 px-3" onclick={() => switching.turn('devices', false)}>{t.places.turnOff}</Button>
{/snippet}

{#snippet houseRow(house: NonNullable<Places['network']>)}
  <PlaceRow title={t.places.house} detail={house.trouble ? t.places.houseTrouble(capitalized(computer.this))[house.trouble] : house.on && house.address && !account ? house.address : t.places.houseNote}>
    {#snippet start()}<IconTile icon="wifi" tone="blue" />{/snippet}
    {#snippet end()}<Switch aria-label={t.places.house} checked={house.on} onclick={turnHouse} />{/snippet}
  </PlaceRow>
{/snippet}

{#snippet devicesRow(network: Places['private'])}
  <PlaceRow
    title={t.places.devices}
    detail={trouble && trouble !== 'missing' ? t.places.trouble[trouble].row : network.on && network.name && !account ? network.name : t.places.devicesNote}
  >
    {#snippet start()}<IconTile icon={more.smartphone} tone="violet" />{/snippet}
    {#snippet end()}
      {#if trouble}
        {@render see(() => switching.showTrouble())}
      {:else if !network.on}
        <Button class="h-11 px-4" onclick={() => switching.turn('devices', true)}>{t.places.turnOn}</Button>
      {:else if network.name && !account}
        <CopyButton text="https://{network.name}" label={t.places.copyAddress} size={44} />
      {/if}
      {#if account}{@render off()}{/if}
    {/snippet}
  </PlaceRow>
{/snippet}

{#snippet lockRow(found: NonNullable<typeof lock>)}
  <PlaceRow title={found.days === undefined ? t.places.noLock : t.places.lockEnds(found.days)} detail={t.places.lock[found.problem].row}>
    {#snippet start()}<IconTile icon={more.warning} tone="orange" size={24} />{/snippet}
    {#snippet end()}{@render see(() => (open = 'lock'))}{/snippet}
  </PlaceRow>
{/snippet}

<!-- Shown once it has its size, or the bottom of it stays out of sight. -->
<SettingsCard group="lugar" wanted={wanted && (places !== undefined || asking.failure !== undefined)}>
  {#if asking.failure && switching.open !== 'on' && switching.open !== 'off'}<Alert>{asking.failure}</Alert>{/if}
  {#if accounting.asking.failure && !accounting.open}<Alert>{accounting.asking.failure}</Alert>{/if}
  {#if account?.strange}<Alert>{t.places.strangeNote(computer.this)}</Alert>{/if}
  {#if !places || !network}
    {#if asking.busy}<Spinner label={t.settingsPage.loading} />{/if}
  {:else if account}
    <FromAnywhere {account} {accounting}>
      <!-- What was opened before stays to be turned off. -->
      {#if house?.on}{@render houseRow(house)}{/if}
      {#if network.on}{@render devicesRow(network)}{/if}
      {#if lock}{@render lockRow(lock)}{/if}
    </FromAnywhere>
  {:else}
    <ul class="flex flex-col gap-3">
      <PlaceRow title={capitalized(computer.in)} detail={places.local}>
        {#snippet start()}<IconTile icon={more.monitor} tone="green" />{/snippet}
        {#snippet end()}<Tag tone="green">{t.places.on}</Tag>{/snippet}
      </PlaceRow>
      {#if house}{@render houseRow(house)}{/if}
      {@render devicesRow(network)}
      {#if lock}
        {@render lockRow(lock)}
      {:else}
        <PlaceRow title={t.places.own} detail={places.own ?? t.places.ownNote}>
          {#snippet start()}<IconTile icon={more.server} tone="orange" />{/snippet}
          {#snippet end()}
            {#if places?.own}
              <Tag tone="green">{t.places.on}</Tag>
            {:else}
              <Button look="quiet" class="h-11 px-3" onclick={() => (open = 'server')}>{t.places.how}</Button>
            {/if}
          {/snippet}
        </PlaceRow>
      {/if}
    </ul>
    {#if network.on || house?.on || places.own}
      <div class="flex flex-wrap gap-2">
        <Button class="h-11 flex-1 px-4 whitespace-nowrap" onclick={() => (open = 'pair')}>{t.places.pair}</Button>
        {#if network.on}{@render off()}{/if}
      </div>
    {/if}
    {#if trouble || lock}
      <p class="text-13 text-muted">{t.places.workingNote}</p>
    {:else if !network.on && !house?.on && !places.own}
      <p class="text-13 text-muted">{t.places.closedNote}</p>
    {/if}
  {/if}
</SettingsCard>

<SwitchDialogs {switching} />
<AccountDialogs {accounting} />
{#if open === 'lock' && lock}
  <Window title={t.places.lockTitle} onclose={() => (open = undefined)}>
    <p class="text-15 leading-[22px] text-muted">{t.places.lock[lock.problem].what}</p>
    {#snippet actions()}
      <Button look="quiet" onclick={() => (open = undefined)}>{t.close}</Button>
    {/snippet}
  </Window>
{:else if open === 'server'}
  <ServerDialog onclose={() => (open = undefined)} />
{:else if open === 'pair'}
  <PairDialog onclose={() => (open = undefined)} />
{/if}
