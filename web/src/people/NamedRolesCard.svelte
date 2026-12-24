<script module lang="ts">
  import { later } from '../lib/lazy'

  const dialog = later(() => import('./RoleDialog.svelte'))
</script>

<script lang="ts">
  import type { Agent, NamedRole, PeopleQuestion, Person } from '../lib/protocol'
  import { t } from '../lib/page-texts'
  import Icon from '../ui/Icon.svelte'
  import IconButton from '../ui/IconButton.svelte'
  import IconTile from '../ui/IconTile.svelte'
  import type { IconSource } from '../ui/icons'
  import { more } from '../ui/moreIcons'

  type Props = { roles: NamedRole[]; people: Person[]; agents: Agent[]; ask: (question: PeopleQuestion) => void }
  let { roles, people, agents, ask }: Props = $props()

  const id = $props.id()

  /** The one being looked at. The administrator's comes with the program. */
  let open = $state.raw<NamedRole | 'admin' | 'new'>()

  function summary({ role, answers, bots }: NamedRole): string {
    if (role === 'admin') return t.namedRoles.cares
    return role === 'viewer' ? t.namedRoles.watches : t.namedRoles.talks(bots?.length ?? -1, answers)
  }
</script>

{#snippet row(icon: IconSource, tone: 'blue' | 'pink', name: string, detail: string, choose: () => void)}
  <li>
    <button type="button" class="flex min-h-15 w-full items-center gap-3 rounded-2xl bg-field px-3.5 py-2.5 text-left" onclick={choose}>
      <IconTile {icon} {tone} />
      <span class="flex min-w-0 flex-1 flex-col">
        <span class="truncate leading-5 font-semibold">{name}</span>
        <span class="text-13 text-muted">{detail}</span>
      </span>
      <Icon name={more.chevronRight} size={18} class="flex-none text-muted" />
    </button>
  </li>
{/snippet}

<section class="card flex-none gap-2! rounded-3xl! p-5!" aria-labelledby="{id}-title">
  <header class="flex items-center gap-3 pb-1">
    <IconTile icon={more.contact} tone="blue" />
    <h2 class="flex-1 text-16 font-semibold" id="{id}-title">{t.namedRoles.title}</h2>
    <IconButton icon="plus" label={t.namedRoles.add} look="field" size={36} iconSize={16} onclick={() => (open = 'new')} />
  </header>
  <ul class="flex flex-col gap-2">
    {@render row('shield', 'blue', t.people.roles.admin, t.namedRoles.cares, () => (open = 'admin'))}
    {#each roles as role (role.id)}
      {@render row(more.smile, 'pink', role.name, summary(role), () => (open = role))}
    {/each}
  </ul>
</section>

{#if open}
  {#await dialog() then { default: RoleDialog }}
    <RoleDialog named={open} {people} {agents} {ask} onclose={() => (open = undefined)} />
  {/await}
{/if}
