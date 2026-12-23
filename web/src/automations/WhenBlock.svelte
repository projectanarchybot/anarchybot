<script lang="ts">
  import { choosable } from '../lib/agents'
  import { useApp } from '../lib/app.svelte'
  import { t } from '../lib/page-texts'
  import type { AutomationPlan, CallAddress, Workspace } from '../lib/protocol'
  import CallSecret from '../routines/CallSecret.svelte'
  import Button from '../ui/Button.svelte'
  import { more } from '../ui/moreIcons'
  import Select from '../ui/Select.svelte'
  import Block from './Block.svelte'
  import { FIELDS, known, type Field } from './plan'
  import Word from './Word.svelte'

  type Props = {
    draft: AutomationPlan
    workspace: Workspace
    /** Once it is saved there is something to make an address for. */
    saved: boolean
    address?: CallAddress
    onaddress: () => void
    onremove?: () => void
  }
  let { draft, workspace, saved, address, onaddress, onremove }: Props = $props()

  const app = useApp()
  const words = $derived(t.automations)

  const fields = $derived(known(draft.event) ? FIELDS[draft.event] : [])
  /** Shown in the sentence: the first of the event, and those that were given a value. The subject is said under "only if". */
  const shown = $derived(fields.filter((field, at) => field !== 'subject' && (at === 0 || draft.with?.[field] !== undefined)))
  const hidden = $derived(fields.filter((field) => !shown.includes(field) && draft.with?.[field] === undefined))

  function set(field: Field, value: string | undefined) {
    const next = { ...draft.with }
    if (value === undefined) delete next[field]
    else next[field] = value
    if (Object.keys(next).length > 0) draft.with = next
    else delete draft.with
  }

  function choose(event: string) {
    if (!known(event)) return
    draft.event = event
    delete draft.with
  }

  const icon = $derived(draft.event === 'mail_arrived' ? more.mail : 'zap')

  /** The choices of a field that is not written. The value it has is always among them. */
  function options(field: Field): [string, string][] | undefined {
    const list: [string, string][] | undefined =
      field === 'type'
        ? Object.entries(words.fileTypes)
        : field === 'kind'
          ? Object.entries(words.kinds)
          : field === 'bot'
            ? choosable(workspace.agents).map((one) => [one.id, one.name])
            : undefined
    const value = draft.with?.[field]
    if (list && value && !list.some(([key]) => key === value)) list.push([value, field === 'bot' ? app.agent(value).name : value])
    return list
  }

  const items = $derived([
    ...hidden.map((field) => ({ name: words.addField(words.fields[field].name), chosen: () => set(field, '') })),
    ...shown.slice(1).map((field) => ({ name: words.removeFilter(words.fields[field].name), chosen: () => set(field, undefined) })),
    ...(onremove ? [{ name: words.remove, danger: true, chosen: onremove }] : []),
  ])
</script>

<Block label={words.when} tone="orange" {icon} {items}>
  {#if known(draft.event)}
    {const lead = $derived(words.events[draft.event].lead)}
    {#if lead}<span>{lead}</span>{/if}
    <Select look="word" aria-label={words.event} value={draft.event} onchoose={choose}>
      {#each Object.entries(words.events) as [event, one] (event)}
        <option value={event}>{one.word}</option>
      {/each}
    </Select>
  {:else}
    <span>{words.unknown(draft.event)}</span>
  {/if}
  {#each shown as field (field)}
    {const word = $derived(words.fields[field])}
    {const list = $derived(options(field))}
    <span>{word.lead}</span>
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
        bind:value={() => draft.with?.[field] ?? '', (value) => set(field, value || (field === shown[0] ? undefined : ''))}
      />
    {/if}
  {/each}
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
