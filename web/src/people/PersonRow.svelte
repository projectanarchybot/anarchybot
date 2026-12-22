<script module lang="ts">
  import { later } from '../lib/lazy'

  const confirm = later(() => import('../ui/Confirm.svelte'))
</script>

<script lang="ts">
  import { now } from '../lib/clock.svelte'
  import { writtenAt } from '../lib/format'
  import type { Person, PeopleQuestion, Role } from '../lib/protocol'
  import { t } from '../lib/page-texts'
  import { t as first } from '../lib/texts'
  import { hangUnder } from '../ui/hang'
  import IconButton from '../ui/IconButton.svelte'
  import Popover from '../ui/Popover.svelte'
  import Select from '../ui/Select.svelte'
  import Tag from '../ui/Tag.svelte'
  import Initial from './Initial.svelte'
  import RoleOptions from './RoleOptions.svelte'

  type Props = {
    person: Person
    /** Whether it is the one looking. */
    you: boolean
    tone: number
    ask: (question: PeopleQuestion) => void
    /** Opens the writing of the name of who looks. */
    onrename: () => void
  }
  let { person, you, tone, ask, onrename }: Props = $props()

  const id = $props.id()
  const name = $derived(person.name || (you ? first.you : first.owner))
  const detail = $derived.by(() => {
    if (person.seenAt !== undefined) return writtenAt(person.seenAt, now(), false)
    return person.at === undefined ? t.people.here : t.people.hereAt(person.at)
  })

  let menu = $state<HTMLElement>()
  let opener = $state<HTMLElement>()
  let removing = $state(false)
</script>

<li class="flex min-h-18 items-center gap-3 py-3.5 max-mid:gap-2">
  <Initial {name} {tone} />
  <span class="flex min-w-0 flex-1 flex-col">
    <span class="truncate leading-5 font-medium">{name}</span>
    <span class="text-13 text-muted mid:truncate">{detail}</span>
  </span>
  {#if person.role === 'owner'}
    <Tag>{t.people.roles.owner}</Tag>
    {#if you}<IconButton icon="pencil" label={t.people.rename} onclick={onrename} />{/if}
  {:else}
    <Select class="w-37.5 flex-none max-mid:w-30 [&>select]:h-10 [&>select]:w-full max-mid:[&>select]:h-11 max-mid:[&>select]:pr-8 max-mid:[&>select]:pl-3" aria-label={t.people.roleOf(name)} value={person.role} onchoose={(role) => ask({ type: 'setRole', id: person.id, role: role as Role })}>
      <RoleOptions />
    </Select>
    <span class="flex flex-none" bind:this={opener}>
      <IconButton icon="ellipsis" label={t.people.more(name)} popovertarget={id} />
    </span>
    <Popover {id} style="--width: 224px" sheet bind:element={menu} onbeforetoggle={(event) => event.newState === 'open' && menu && opener && hangUnder(menu, opener)}>
      <button
        type="button"
        class="flex h-12 w-full items-center rounded-2xl px-3.5 text-left font-medium text-red-ink hover:bg-field focus-visible:bg-field max-mid:h-16 max-mid:text-16"
        onclick={() => {
          menu?.hidePopover()
          removing = true
        }}
      >
        {t.people.remove}
      </button>
    </Popover>
  {/if}
</li>

{#if removing}
  {#await confirm() then { default: Confirm }}
    <Confirm
      icon="trash"
      title={t.people.removeTitle(name)}
      text={t.people.removeText}
      confirmLabel={t.people.remove}
      onconfirm={() => {
        removing = false
        ask({ type: 'removePerson', id: person.id })
      }}
      oncancel={() => (removing = false)}
    />
  {/await}
{/if}
