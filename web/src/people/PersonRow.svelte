<script module lang="ts">
  import { later } from '../lib/lazy'

  const confirm = later(() => import('../ui/Confirm.svelte'))
</script>

<script lang="ts">
  import { now } from '../lib/clock.svelte'
  import { writtenAt } from '../lib/page-format'
  import type { NamedRole, Person, PeopleQuestion, Role } from '../lib/protocol'
  import { t } from '../lib/page-texts'
  import { t as first } from '../lib/texts'
  import IconButton from '../ui/IconButton.svelte'
  import RowMenu from '../ui/RowMenu.svelte'
  import Select from '../ui/Select.svelte'
  import Tag from '../ui/Tag.svelte'
  import Initial from './Initial.svelte'
  import RoleOptions from './RoleOptions.svelte'

  type Props = {
    person: Person
    /** Whether it is the one looking. */
    you: boolean
    tone: number
    /** The roles with a name, which can be given too. */
    roles: NamedRole[]
    ask: (question: PeopleQuestion) => void
    /** Opens the writing of the name of who looks. */
    onrename: () => void
  }
  let { person, you, tone, roles, ask, onrename }: Props = $props()

  /** A role with a name is chosen as `role:` and its id. */
  function give(chosen: string) {
    const named = roles.find((one) => `role:${one.id}` === chosen)
    ask({ type: 'setRole', id: person.id, ...(named ? { role: named.role, roleId: named.id } : { role: chosen as Role }) })
  }

  const name = $derived(person.name || (you ? first.you : first.owner))
  const detail = $derived.by(() => {
    if (person.seenAt !== undefined) return writtenAt(person.seenAt, now(), false)
    return person.at === undefined ? t.people.here : t.people.hereAt(person.at)
  })

  let removing = $state(false)
</script>

<li class="flex min-h-18 items-center gap-3 py-3.5 max-mid:gap-2">
  <Initial {name} {tone} person={person.id} />
  <span class="flex min-w-0 flex-1 flex-col">
    <span class="truncate leading-5 font-medium">{name}</span>
    <span class="text-13 text-muted mid:truncate">{detail}</span>
  </span>
  {#snippet menu()}
    <RowMenu label={t.people.more(name)} items={[{ name: t.people.remove, danger: true, chosen: () => (removing = true) }]} />
  {/snippet}
  {#if person.role === 'owner'}
    <Tag>{t.people.roles.owner}</Tag>
    {#if you}<IconButton icon="pencil" label={t.people.rename} onclick={onrename} />{/if}
  {:else if person.role === 'guest'}
    <!-- Let in to one group: the role of one is not changed, only taken out. -->
    <Tag>{t.people.roles.guest}</Tag>
    {@render menu()}
  {:else}
    <!-- On a phone it grows past its width only for a role whose name would be cut. -->
    <Select class="w-37.5 flex-none max-mid:w-auto max-mid:max-w-37.5 max-mid:min-w-30 [&>select]:h-10 [&>select]:w-full max-mid:[&>select]:field-sizing-content max-mid:[&>select]:h-11 max-mid:[&>select]:pr-8 max-mid:[&>select]:pl-3" aria-label={t.people.roleOf(name)} value={person.roleId ? `role:${person.roleId}` : person.role} onchoose={give}>
      <RoleOptions named={roles} />
    </Select>
    {@render menu()}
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
