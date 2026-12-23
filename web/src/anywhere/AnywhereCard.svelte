<script lang="ts">
  import { onMount } from 'svelte'
  import { useApp } from '../lib/app.svelte'
  import { Asking } from '../lib/asking.svelte'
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
  import SwitchDialog from './SwitchDialog.svelte'
  import TroubleDialog from './TroubleDialog.svelte'

  type Props = { wanted: boolean }
  let { wanted }: Props = $props()

  const app = useApp()
  const asking = new Asking()

  let places = $state.raw<Places>()
  let open = $state<'on' | 'off' | 'trouble' | 'lock' | 'server' | 'pair'>()
  /** Which address is being turned on or off. */
  let turning = $state<'devices' | 'house'>('devices')

  const look = () => asking.run(async () => (places = await app.ask({ type: 'places' })))
  onMount(() => void look())

  const network = $derived(places?.private)
  const house = $derived(places?.network)
  /** The certificate, only while it is not being replaced. */
  const lock = $derived.by(() => {
    const { days, problem } = places?.certificate ?? {}
    return problem === undefined ? undefined : { days, problem }
  })
  const trouble = $derived(network?.on ? network.trouble : undefined)

  /** Turning it on waits for the code; what would keep it off is said first. */
  function turnOn() {
    asking.failure = undefined
    turning = 'devices'
    open = network?.trouble ? 'trouble' : 'on'
  }

  async function change(on: boolean, code?: string) {
    const done = await asking.run(async () => (places = await app.ask({ type: turning === 'house' ? 'setNetwork' : 'setPrivate', on, ...(code !== undefined && { code }) })))
    if (done) open = turning === 'devices' && places?.private.trouble && on ? 'trouble' : undefined
  }

  function turnOff(which: typeof turning) {
    asking.failure = undefined
    turning = which
    if (places?.needsCode) open = 'off'
    else void change(false)
  }

  /** The switch only moves once it is done: turning it on waits for the code. */
  function turnHouse(event: MouseEvent) {
    event.preventDefault()
    if (house?.on) return turnOff('house')
    asking.failure = undefined
    turning = 'house'
    open = 'on'
  }

  /** Looks again, and goes on to turning it on when nothing keeps it off anymore. */
  async function retry() {
    if (!(await look())) return
    const now = places?.private
    if (now?.trouble === undefined) open = now?.on ? undefined : 'on'
    else if (now.trouble === 'gone') open = 'on'
  }
</script>

{#snippet see(press: () => void)}
  <Button class="h-11 px-4" onclick={press}>{t.places.see}</Button>
{/snippet}

<!-- Shown once it has its size, or the bottom of it stays out of sight. -->
<SettingsCard group="lugar" wanted={wanted && (places !== undefined || asking.failure !== undefined)}>
  {#if asking.failure && open !== 'on' && open !== 'off'}<Alert>{asking.failure}</Alert>{/if}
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
            {@render see(() => (open = 'trouble'))}
          {:else if !network.on}
            <Button class="h-11 px-4" onclick={turnOn}>{t.places.turnOn}</Button>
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
        {#if network.on}<Button look="quiet" class="ml-auto h-11 px-3" onclick={() => turnOff('devices')}>{t.places.turnOff}</Button>{/if}
      </div>
    {/if}
    {#if trouble || lock}
      <p class="text-13 text-muted">{t.places.workingNote}</p>
    {:else if !network.on && !house?.on && !places.own}
      <p class="text-13 text-muted">{t.places.closedNote}</p>
    {/if}
  {/if}
</SettingsCard>

{#if open === 'on' || open === 'off'}
  <SwitchDialog
    on={open === 'on'}
    of={turning}
    name={turning === 'house' ? house?.address : network?.name}
    busy={asking.busy}
    failure={asking.failure}
    onclose={() => (open = undefined)}
    onconfirm={(code) => void change(open === 'on', code)}
  />
{:else if open === 'trouble' && network?.trouble}
  <TroubleDialog trouble={network.trouble} busy={asking.busy} onclose={() => (open = undefined)} onretry={() => void retry()} />
{:else if open === 'lock' && lock}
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
