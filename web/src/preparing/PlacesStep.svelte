<script lang="ts">
  import ServerDialog from '../anywhere/ServerDialog.svelte'
  import SwitchDialogs from '../anywhere/SwitchDialogs.svelte'
  import { Switching, type Address } from '../anywhere/switching.svelte'
  import { narrow } from '../lib/app.svelte'
  import { t } from '../lib/page-texts'
  import type { AgentColor } from '../lib/protocol'
  import BrandMark from '../ui/BrandMark.svelte'
  import { markOf } from '../ui/brands'
  import CopyButton from '../ui/CopyButton.svelte'
  import DoneMark from '../ui/DoneMark.svelte'
  import Icon from '../ui/Icon.svelte'
  import IconTile from '../ui/IconTile.svelte'
  import type { IconSource } from '../ui/icons'
  import { more } from '../ui/moreIcons'
  import Spinner from '../ui/Spinner.svelte'
  import Tag from '../ui/Tag.svelte'
  import type { ServerState } from './server.svelte'
  import Step from './Step.svelte'

  type Props = { server: ServerState }
  let { server }: Props = $props()

  const words = $derived(t.preparing.places)
  const places = $derived(server.places)
  const house = $derived(places?.network)

  /** What was marked and is still to be turned on or off. */
  let marks = $state<Partial<Record<Address, boolean>>>({})
  let serverShown = $state(false)

  const isOn = (which: Address): boolean => (which === 'house' ? house?.on : places?.private.on) === true
  const marked = (which: Address): boolean => marks[which] ?? isOn(which)
  const pending = $derived((['house', 'devices'] as const).filter((which) => marks[which] !== undefined && marks[which] !== isOn(which)))

  const switching = new Switching({
    // svelte-ignore state_referenced_locally
    app: server.app,
    places: () => server.places,
    keep: (kept) => (server.places = kept),
    done: () => {
      delete marks[switching.which]
      goOn()
    },
  })

  /** One at a time: each asks what it has to, and then the next one. */
  function goOn() {
    const next = pending[0]
    if (next === undefined) void server.go(3)
    else switching.turn(next, marked(next))
  }

  type Place = { icon: IconSource; tone: AgentColor; title: string; sub: string; note: string; short: string; mark?: string; fixed?: boolean; on?: boolean }
</script>

{#snippet face(place: Place)}
  <!-- The mark goes beside the icon on a screen with room, and after the words on a phone. -->
  <span class="flex items-center justify-between max-mid:contents">
    <span class="flex max-mid:order-1"><IconTile icon={place.icon} tone={place.tone} size={narrow.current ? 36 : 44} /></span>
    <span class="flex max-mid:order-3">
      {#if place.fixed}
        {#if narrow.current}<DoneMark />{:else}<Tag tone="green">{words.works}</Tag>{/if}
      {:else if place.on}
        <DoneMark tone="blue" />
      {:else}
        <span class="size-6 rounded-full border-[1.5px] border-outline"></span>
      {/if}
    </span>
  </span>
  <span class="flex min-w-0 flex-col gap-0.5 max-mid:order-2 max-mid:flex-1 max-mid:gap-0">
    <span class="text-[calc(17px*var(--letters,1))] font-semibold max-mid:text-15">{place.title}</span>
    {#if narrow.current}
      <span class="truncate text-13 text-muted">{place.short}</span>
    {:else}
      <span class="text-14 wrap-anywhere">{place.sub}</span>
      <span class="flex items-center gap-1.5 text-13 text-muted"><BrandMark src={place.mark} size={16} />{place.note}</span>
    {/if}
  </span>
{/snippet}

{#snippet card(place: Place, act?: { check: () => void } | { open: () => void })}
  {const look = $derived([
    'relative flex w-full flex-col gap-3.5 rounded-[26px] border bg-card p-5 text-left mid:min-h-44 max-mid:min-h-19 max-mid:flex-row max-mid:items-center max-mid:gap-3 max-mid:rounded-[22px] max-mid:px-3.5 max-mid:py-2',
    place.on ? 'border-blue shadow-[inset_0_0_0_1px_var(--blue)]' : 'border-line',
  ])}
  <li class="flex">
    {#if act && 'check' in act}
      <label class={[look, 'cursor-pointer has-focus-visible:outline-2 has-focus-visible:outline-blue']}>
        {@render face(place)}
        <input type="checkbox" class="absolute inset-0 cursor-pointer appearance-none rounded-[inherit] focus-visible:outline-none" checked={place.on} onchange={act.check} />
      </label>
    {:else if act}
      <button type="button" class={look} onclick={act.open}>{@render face(place)}</button>
    {:else}
      <div class={look}>{@render face(place)}</div>
    {/if}
  </li>
{/snippet}

<Step {server} step={2} title={words.title} note={words.note} next={{ label: pending.some((which) => marked(which)) ? words.turnOn : undefined, busy: switching.asking.busy, run: goOn }}>
  {#if places}
    <ul class="grid grid-cols-2 gap-3 max-mid:grid-cols-1 max-mid:gap-2">
      {@render card({ icon: more.monitor, tone: 'green', title: t.places.here, sub: places.local, note: words.hereNote, short: words.works, fixed: true })}
      {#if house}
        {const address = $derived(house.address ?? '')}
        {@render card(
          {
            icon: 'wifi',
            tone: 'blue',
            title: t.places.house,
            sub: house.trouble ? t.places.houseTrouble[house.trouble] : words.houseAddress(address),
            note: words.houseNote,
            short: house.trouble ? t.places.houseTrouble[house.trouble] : address,
            on: marked('house'),
          },
          { check: () => (marks.house = !marked('house')) },
        )}
      {/if}
      {@render card(
        {
          icon: more.smartphone,
          tone: 'violet',
          title: words.anywhere,
          sub: places.private.on && places.private.name ? places.private.name : t.places.devicesNote,
          note: words.anywhereNote,
          short: places.private.on && places.private.name ? places.private.name : words.anywhereShort,
          mark: markOf('tailscale'),
          on: marked('devices'),
        },
        {
          check: () => {
            // Without its program there is nothing to mark: what is missing is said at once.
            if (places.private.trouble && !places.private.on) switching.showTrouble()
            else marks.devices = !marked('devices')
          },
        },
      )}
      {@render card(
        {
          icon: 'globe',
          tone: 'orange',
          title: t.places.own,
          sub: places.own ?? words.ownExample,
          note: words.ownNote,
          short: places.own ?? words.ownExample,
          fixed: places.own !== undefined,
        },
        places.own === undefined ? { open: () => (serverShown = true) } : undefined,
      )}
    </ul>
    {#if house?.address && marked('house')}
      {#if narrow.current}
        <p class="text-13 text-muted">{words.noLock}</p>
      {:else}
        <div class="flex min-h-15 items-center gap-3 rounded-[18px] bg-blue-soft px-4 py-2 text-blue-ink">
          <Icon name="wifi" size={20} />
          <span class="flex min-w-0 flex-1 flex-col wrap-anywhere">
            <span class="text-15 leading-[21px] font-semibold">http://{house.address}</span>
            <span class="text-13 leading-[18px]">{words.open}</span>
          </span>
          <CopyButton text="http://{house.address}" label={t.places.copyAddress} size={44} />
        </div>
      {/if}
    {/if}
    {#if switching.asking.failure && switching.open === undefined}<p class="text-13 text-red-ink" role="alert">{switching.asking.failure}</p>{/if}
  {:else if server.looking.busy}
    <Spinner label={t.settingsPage.loading} />
  {/if}
</Step>

<SwitchDialogs {switching} />
{#if serverShown}<ServerDialog onclose={() => (serverShown = false)} />{/if}
