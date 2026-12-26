<script lang="ts">
  import { choosable } from '../lib/agents'
  import { useApp } from '../lib/app.svelte'
  import { weekdayName } from '../lib/page-format'
  import { t } from '../lib/page-texts'
  import type { AutomationEvent, AutomationPlan, Automations, CallAddress, Missing, Workspace } from '../lib/protocol'
  import CallSecret from '../routines/CallSecret.svelte'
  import Button from '../ui/Button.svelte'
  import Select from '../ui/Select.svelte'
  import Block from './Block.svelte'
  import EventChooser from './EventChooser.svelte'
  import { blockOf, FIELDS, known, missable, type Field } from './plan'
  import Word from './Word.svelte'

  type Props = {
    draft: AutomationPlan
    workspace: Workspace
    /** What the person watches and the places they marked. */
    own: Pick<Automations, 'watches' | 'places'>
    /** Once it is saved there is something to make an address for. */
    saved: boolean
    address?: CallAddress
    onaddress: () => void
    onremove?: () => void
  }
  let { draft, workspace, own, saved, address, onaddress, onremove }: Props = $props()

  const app = useApp()
  const words = $derived(t.automations)

  const fields = $derived(known(draft.event) ? FIELDS[draft.event] : [])
  /** Shown in the sentence: the first of the event, and those that were given a value. The subject is said under "only if". */
  const shown = $derived(fields.filter((field, at) => field !== 'subject' && (at === 0 || draft.with?.[field] !== undefined)))
  const hidden = $derived(fields.filter((field) => !shown.includes(field) && draft.with?.[field] === undefined))

  const said = $derived(known(draft.event) ? (draft.missing && missable(draft.event) ? words.missed[draft.event] : words.events[draft.event]) : undefined)
  /** Nothing is set off by a place while the person marked none. */
  const events = $derived(
    Object.entries(draft.missing ? words.missed : words.events).filter(([event]) => event !== 'place' || own.places.length > 0 || draft.event === 'place') as [
      AutomationEvent,
      { lead: string; word: string },
    ][],
  )

  function set(field: Field, value: string | undefined) {
    const next = { ...draft.with }
    if (value === undefined) delete next[field]
    else next[field] = value
    if (Object.keys(next).length > 0) draft.with = next
    else delete draft.with
  }

  function choose(event: AutomationEvent) {
    draft.event = event
    delete draft.with
    // A quiet is of some time: an hour until the person picks another.
    if (event === 'quiet') draft.with = { after: '60' }
    if (!missable(event)) delete draft.missing
  }

  /** What did not happen is not gathered, and no bot can judge it. */
  function wait() {
    draft.missing = { every: 'month', day: 5 }
    delete draft.gather
    if (draft.onlyIf?.kind === 'sentence') delete draft.onlyIf
  }

  const look = $derived(blockOf(draft.event))

  /** The choices of a field that is not written. The value it has is always among them. */
  function options(field: Field): [string, string][] | undefined {
    const list: [string, string][] | undefined =
      field === 'type'
        ? Object.entries(words.fileTypes)
        : field === 'kind'
          ? Object.entries(words.kinds)
          : field === 'bot'
            ? choosable(workspace.agents).map((one) => [one.id, one.name])
            : field === 'watch'
              ? own.watches.filter((one) => one.kind === (draft.event === 'price_under' ? 'price' : 'page')).map((one) => [one.id, one.name])
              : field === 'place'
                ? own.places.map((one) => [one.name, one.name])
                : field === 'moved'
                  ? Object.entries(words.moved)
                  : field === 'after' && draft.event === 'quiet'
                    ? Object.entries(words.quietFor)
                    : undefined
    const value = draft.with?.[field]
    if (list && value && !list.some(([key]) => key === value)) list.push([value, field === 'bot' ? app.agent(value).name : value])
    return list
  }

  const DAYS = Array.from({ length: 31 }, (_, at) => at + 1)
  // A week that starts on a Monday, for the names of its days.
  const WEEK = Array.from({ length: 7 }, (_, at) => weekdayName(new Date(2027, 0, 4 + at).getTime()).toLowerCase())
  const HOURS = Array.from({ length: 24 }, (_, at) => at)

  function chooseDay(value: string) {
    const [every, day] = value.split(':')
    draft.missing = { ...draft.missing, every: every as Missing['every'], day: Number(day) }
  }

  const waiting = $derived.by(() => {
    const missing = draft.missing
    if (missing) {
      const { hour, ...rest } = missing
      return [
        { name: words.whenItHappens, chosen: () => void delete draft.missing },
        hour === undefined
          ? { name: words.addField(words.atHour.name), chosen: () => (draft.missing = { ...rest, hour: 18 }) }
          : { name: words.removeFilter(words.atHour.name), chosen: () => (draft.missing = rest) },
      ]
    }
    return [
      ...(missable(draft.event) ? [{ name: words.ifMissing, chosen: wait }] : []),
      ...(draft.gather ? [] : [{ name: words.gather, chosen: () => (draft.gather = 'hour') }]),
    ]
  })

  const items = $derived([
    ...hidden.map((field) => ({ name: words.addField(words.fields[field].name), chosen: () => set(field, '') })),
    ...shown.slice(1).map((field) => ({ name: words.removeFilter(words.fields[field].name), chosen: () => set(field, undefined) })),
    ...waiting,
    ...(onremove ? [{ name: words.remove, danger: true, chosen: onremove }] : []),
  ])
</script>

<Block label={words.when} tone="orange" icon={look.icon} color={look.color} {items}>
  {#if said}
    {#if said.lead}<span>{said.lead}</span>{/if}
    <EventChooser value={draft.event} {events} word={said.word} onchoose={choose} />
  {:else}
    <span>{words.unknown(draft.event)}</span>
  {/if}
  {#each shown as field (field)}
    {const word = $derived(words.fields[field])}
    {const list = $derived(options(field))}
    {#if word.lead}<span>{word.lead}</span>{/if}
    {#if list}
      <Select look="word" aria-label={word.name} value={draft.with?.[field] ?? ''} onchoose={(value) => set(field, value || undefined)}>
        <option value="">{word.any}</option>
        {#each list as [value, name] (value)}
          <option {value}>{name}</option>
        {/each}
      </Select>
    {:else if field === 'after' || field === 'before'}
      <Word type="number" min="0" class="w-24" aria-label={word.name} bind:value={() => draft.with?.[field] ?? '', (value) => set(field, String(value ?? ''))} />
      <span>{field === 'after' && draft.event !== 'bot_waits' ? words.hours : words.minutes}</span>
    {:else}
      <Word
        aria-label={word.name}
        placeholder={word.any}
        inputmode={field === 'under' || field === 'over' ? 'decimal' : undefined}
        required={field === 'over'}
        bind:value={() => draft.with?.[field] ?? '', (value) => set(field, value || (field === shown[0] ? undefined : ''))}
      />
    {/if}
  {/each}
  {#if draft.missing}
    {const missing = $derived(draft.missing)}
    <span class="basis-full"></span>
    <span>{words.until[missing.every]}</span>
    <Select look="word" aria-label={words.untilWhen} value={`${missing.every}:${missing.day}`} onchoose={chooseDay}>
      <optgroup label={words.inMonth}>
        {#each DAYS as day (day)}
          <option value={`month:${day}`}>{words.monthDay(day)}</option>
        {/each}
      </optgroup>
      <optgroup label={words.inWeek}>
        {#each WEEK as name, at (name)}
          <option value={`week:${at + 1}`}>{name}</option>
        {/each}
      </optgroup>
    </Select>
    {#if missing.hour !== undefined}
      <span>{words.atHour.lead}</span>
      <Select look="word" aria-label={words.atHour.name} value={String(missing.hour)} onchoose={(hour) => (draft.missing = { ...missing, hour: Number(hour) })}>
        {#each HOURS as hour (hour)}
          <option value={String(hour)}>{hour}:00</option>
        {/each}
      </Select>
    {/if}
  {/if}
  {#if draft.event === 'call'}
    <div class="flex basis-full flex-col items-start gap-2 text-14">
      {#if address}
        <CallSecret {address} />
      {:else if saved}
        <Button class="h-10 px-4.5 max-mid:h-11" onclick={onaddress}>{words.newAddress}</Button>
      {:else}
        <p class="text-13 text-muted">{words.address}</p>
      {/if}
    </div>
  {/if}
</Block>
