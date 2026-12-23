<script lang="ts">
  import { list } from '../lib/format'
  import { capitalized } from '../lib/page-format'
  import { t } from '../lib/page-texts'
  import { engineNames } from '../lib/texts'
  import Icon from '../ui/Icon.svelte'
  import IconTile from '../ui/IconTile.svelte'
  import { more } from '../ui/moreIcons'
  import DoneMark from '../ui/DoneMark.svelte'
  import { gigabytes, SYSTEMS, type ServerState } from './server.svelte'

  /** `step` is the one under way, from 0; after the five, all are done. */
  type Props = { server: ServerState; step: number }
  let { server, step }: Props = $props()

  const app = $derived(server.app)
  const words = $derived(t.preparing)

  const ITEMS = [
    { key: 'check', icon: more.monitor, tone: 'green' },
    { key: 'account', icon: more.key, tone: 'yellow' },
    { key: 'places', icon: 'globe', tone: 'blue' },
    { key: 'phone', icon: more.smartphone, tone: 'violet' },
    { key: 'care', icon: 'shield', tone: 'green' },
  ] as const

  /** What was done in a step, in a few words. */
  function done(key: (typeof ITEMS)[number]['key']): string {
    if (key === 'check') {
      const { computer } = server
      if (!computer) return ''
      const free = computer.free === undefined ? '' : `, ${words.check.free(gigabytes(computer.free))}`
      return `${SYSTEMS[computer.system]}${free}`
    }
    if (key === 'account') {
      const accounts = app.settings?.engines.filter((engine) => engine.account).map((engine) => engineNames[engine.engine]) ?? []
      if (accounts.length > 0) return t.models.areConnected(list(accounts), accounts.length)
      return app.settings?.providers.length ? words.account.service : ''
    }
    if (key === 'places') {
      const { places } = server
      const on = [places?.network?.on && words.places.saidHouse, places?.private.on && words.places.saidAnywhere, places?.own && words.places.saidOwn].filter((part) => typeof part === 'string')
      return on.length > 0 ? list([words.places.saidHere, ...on]) : words.places.onlyHere
    }
    if (key === 'phone') {
      const others = app.settings?.sessions.filter((session) => !session.current) ?? []
      return others.toSorted((a, b) => b.at - a.at)[0]?.name ?? words.phone.none
    }
    const kept = [server.upkeep?.autostart && words.care.saidStarts, app.settings?.backup.daily && words.care.saidCopies].filter((part) => typeof part === 'string')
    return kept.length > 0 ? capitalized(list(kept)) : words.care.asLeft
  }
</script>

<!-- What a person has already set up, read and not pressed. -->
<div class="flex w-100 flex-col gap-4.5 rounded-[28px] surface p-6">
  <div class="flex items-center gap-4">
    <Icon name={more.server} size={72} color={step >= ITEMS.length ? 'green' : 'orange'} />
    <span class="flex flex-col gap-0.5">
      <span class="text-20 font-semibold">{words.yourServer}</span>
      <span class={['text-14', step >= ITEMS.length ? 'text-green-ink' : 'text-muted']}>{step >= ITEMS.length ? words.on : words.underWay}</span>
    </span>
  </div>
  <ul class="flex flex-col gap-1">
    {#each ITEMS as item, index (item.key)}
      <li class={['flex min-h-15 items-center gap-3 rounded-[18px] px-3.5', index === step && 'bg-field']} aria-current={index === step ? 'step' : undefined}>
        <IconTile icon={item.icon} tone={index <= step ? item.tone : 'field'} size={32} />
        <span class="flex min-w-0 flex-1 flex-col">
          <span class={['leading-5 font-semibold', index > step && 'text-muted']}>{words.stepNames[item.key]}</span>
          <span class="truncate text-13 text-muted">{index < step ? done(item.key) : index === step ? words.now : words.after}</span>
        </span>
        {#if index < step}<DoneMark size={22} />{/if}
      </li>
    {/each}
  </ul>
</div>
