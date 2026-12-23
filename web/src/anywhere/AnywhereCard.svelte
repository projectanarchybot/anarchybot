<script lang="ts">
  import { onMount } from 'svelte'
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
  import PairDialog from './PairDialog.svelte'
  import PlaceRow from './PlaceRow.svelte'
  import ServerDialog from './ServerDialog.svelte'
  import SwitchDialogs from './SwitchDialogs.svelte'
  import { Switching } from './switching.svelte'

  type Props = { wanted: boolean }
  let { wanted }: Props = $props()

  const app = useApp()

  let places = $state.raw<Places>()
  let open = $state<'lock' | 'server' | 'pair'>()

  const switching = new Switching({ app, places: () => places, keep: (kept) => (places = kept) })
  const asking = switching.asking
  onMount(() => void switching.look())

  const network = $derived(places?.private)
  const house = $derived(places?.network)
  /** The certificate, only while it is not being replaced. */
  const lock = $derived.by(() => {
    const { days, problem } = places?.certificate ?? {}
    return problem === undefined ? undefined : { days, problem }
  })
  const trouble = $derived(network?.on ? network.trouble : undefined)

  /** The switch only moves once it is done: turning it on waits for the code. */
  function turnHouse(event: MouseEvent) {
    event.preventDefault()
    switching.turn('house', !house?.on)
  }
</script>

{#snippet see(press: () => void)}
  <Button class="h-11 px-4" onclick={press}>{t.places.see}</Button>
{/snippet}

<!-- Shown once it has its size, or the bottom of it stays out of sight. -->
<SettingsCard group="lugar" wanted={wanted && (places !== undefined || asking.failure !== undefined)}>
  {#if asking.failure && switching.open !== 'on' && switching.open !== 'off'}<Alert>{asking.failure}</Alert>{/if}
  {#if !places || !network}
    {#if asking.busy}<Spinner label={t.settingsPage.loading} />{/if}
  {:else}
    <ul class="flex flex-col gap-3">
      <PlaceRow title={t.places.here} detail={places.local}>
        {#snippet start()}<IconTile icon={more.monitor} tone="green" />{/snippet}
        {#snippet end()}<Tag tone="green">{t.places.on}</Tag>{/snippet}
      </PlaceRow>
      {#if house}
        <PlaceRow title={t.places.house} detail={house.trouble ? t.places.houseTrouble[house.trouble] : house.on && house.address ? house.address : t.places.houseNote}>
          {#snippet start()}<IconTile icon="wifi" tone="blue" />{/snippet}
          {#snippet end()}<Switch aria-label={t.places.house} checked={house.on} onclick={turnHouse} />{/snippet}
        </PlaceRow>
      {/if}
      <PlaceRow
        title={t.places.devices}
        detail={trouble && trouble !== 'missing' ? t.places.trouble[trouble].row : network.on && network.name ? network.name : t.places.devicesNote}
      >
        {#snippet start()}<IconTile icon={more.smartphone} tone="violet" />{/snippet}
        {#snippet end()}
          {#if trouble}
            {@render see(() => switching.showTrouble())}
          {:else if !network.on}
            <Button class="h-11 px-4" onclick={() => switching.turn('devices', true)}>{t.places.turnOn}</Button>
          {:else if network.name}
            <CopyButton text="https://{network.name}" label={t.places.copyAddress} size={44} />
          {/if}
        {/snippet}
      </PlaceRow>
      {#if lock}
        <PlaceRow title={lock.days === undefined ? t.places.noLock : t.places.lockEnds(lock.days)} detail={t.places.lock[lock.problem].row}>
          {#snippet start()}<IconTile icon={more.warning} tone="orange" size={24} />{/snippet}
          {#snippet end()}{@render see(() => (open = 'lock'))}{/snippet}
        </PlaceRow>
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
        {#if network.on}<Button look="quiet" class="ml-auto h-11 px-3" onclick={() => switching.turn('devices', false)}>{t.places.turnOff}</Button>{/if}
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
