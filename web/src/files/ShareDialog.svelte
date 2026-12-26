<script lang="ts">
  import { useApp } from '../lib/app.svelte'
  import { Asking } from '../lib/asking.svelte'
  import { latest } from '../lib/latest.svelte'
  import { capitalized } from '../lib/page-format'
  import { t } from '../lib/page-texts'
  import type { FileShare, FileThing, HousePerson, Workspace } from '../lib/protocol'
  import { namesOf } from '../things/me'
  import Alert from '../ui/Alert.svelte'
  import Bot from '../ui/Bot.svelte'
  import Dialog from '../ui/Dialog.svelte'
  import Face from '../ui/Face.svelte'
  import Icon from '../ui/Icon.svelte'
  import RowMenu from '../ui/RowMenu.svelte'

  type Props = { workspace: Workspace; thing: FileThing; name: string; onclose: () => void }
  let { workspace, thing, name, onclose }: Props = $props()

  const app = useApp()
  const saving = new Asking()
  const known = latest(() => () => app.ask({ type: 'fileAccess', ...thing }))
  const sharing = $derived(known.value)

  let changed = $state.raw<FileShare[]>()
  const entries = $derived(changed ?? sharing?.entries ?? [])

  const sameOne = (a: FileShare, b: FileShare) => a.person === b.person && a.agent === b.agent
  const without = (one: FileShare) => entries.filter((other) => !sameOne(one, other))

  const person = (id: string): HousePerson | undefined => sharing?.house.find((one) => one.id === id)
  const nameOf = (one: FileShare) => (one.agent ? app.agent(one.agent)?.name : person(one.person!)?.name) ?? t.shelf.someone
  const roleOf = (one: HousePerson) => (namesOf(app).mine(one.id) ? capitalized(t.shelf.you) : (one.roleName ?? t.people.roles[one.role]))

  function choose(one: FileShare, choice: 'edits' | 'sees' | 'off') {
    changed = choice === 'off' ? without(one) : entries.map((other) => (sameOne(one, other) ? { ...other, changes: choice === 'edits' } : other))
  }

  const choicesOf = (one: FileShare) => [
    { name: t.shelf.edits, checked: one.changes, chosen: () => choose(one, 'edits') },
    { name: t.shelf.onlySees, checked: !one.changes, chosen: () => choose(one, 'sees') },
    { name: t.shelf.unshare, danger: true, chosen: () => choose(one, 'off') },
  ]

  /** Who may still join: the people of the house but the owner, and the bots. */
  const others = $derived(
    [
      ...(sharing?.house ?? []).filter((one) => one.id !== sharing?.owner && !namesOf(app).mine(one.id)).map((one) => ({ person: one.id })),
      ...workspace.agents.map((one) => ({ agent: one.id })),
    ]
      .map((one): FileShare => ({ ...one, changes: false }))
      .filter((one) => !entries.some((other) => sameOne(one, other))),
  )

  async function save() {
    if (await saving.run(() => app.ask({ type: 'setFileAccess', ...thing, entries }))) onclose()
  }
</script>

{#snippet line(who: FileShare, sub: string, end?: FileShare)}
  <li class="flex min-h-14 items-center gap-3">
    {#if who.agent}<Bot agent={app.agent(who.agent)} size={36} />{:else}<Face name={nameOf(who)} size={36} />{/if}
    <span class="min-w-0 flex-1">
      <span class="block truncate leading-5 font-semibold">{nameOf(who)}</span>
      <span class="block truncate text-13 leading-4.5 text-muted">{sub}</span>
    </span>
    {#if !end}
      <span class="text-13 text-muted">{t.people.roles.owner}</span>
    {:else if sharing?.sets}
      <RowMenu label={nameOf(end)} items={choicesOf(end)}>
        {#snippet trigger(id: string)}
          <button type="button" class="flex h-10 flex-none items-center gap-1.5 rounded-full px-4 font-medium surface max-mid:h-11" popovertarget={id}>
            <span class="sr-only">{nameOf(end)}: </span>{end.changes ? t.shelf.edits : t.shelf.onlySees}<Icon name="chevronDown" size={14} class="text-muted" />
          </button>
        {/snippet}
      </RowMenu>
    {:else}
      <span class="text-13 text-muted">{end.changes ? t.shelf.edits : t.shelf.onlySees}</span>
    {/if}
  </li>
{/snippet}

<Dialog
  title={name}
  width={420}
  submitLabel={sharing?.sets ? t.form.save : undefined}
  cancelLabel={sharing?.sets ? undefined : t.close}
  busy={saving.busy}
  dimmed
  {onclose}
  onsubmit={save}
>
  {#if saving.failure ?? known.failure}<Alert class="mb-2">{saving.failure ?? known.failure}</Alert>{/if}
  {#if sharing}
    <ul class="flex flex-col gap-1">
      {#if sharing.owner}
        {@render line({ person: sharing.owner, changes: true }, person(sharing.owner) ? roleOf(person(sharing.owner)!) : '')}
      {/if}
      {#each entries as entry (entry.person ?? entry.agent)}
        {@render line(entry, entry.agent ? t.shelf.bot : person(entry.person!) ? roleOf(person(entry.person!)!) : '', entry)}
      {/each}
    </ul>
    {#if !sharing.owner}<p class="pt-1 text-13 text-muted">{t.shelf.ofEverybody}</p>{/if}
    {#if sharing.widerThan}<p class="pt-2 text-13 text-muted">{t.shelf.widerThan(sharing.widerThan)}</p>{/if}
    {#if !sharing.sets}
      <p class="pt-2 text-13 text-muted">{t.shelf.onlyOwnerShares}</p>
    {:else if others.length > 0}
      <div class="flex pt-2">
        <RowMenu label={t.shelf.addSomeone} items={others.map((one) => ({ key: one.person ?? one.agent, name: nameOf(one), chosen: () => (changed = [...entries, one]) }))}>
          {#snippet trigger(id: string)}
            <button type="button" class="flex h-11 items-center gap-2 rounded-full px-4 font-medium surface" popovertarget={id}>
              <Icon name="plus" size={16} />{t.shelf.addSomeone}
            </button>
          {/snippet}
        </RowMenu>
      </div>
    {/if}
  {/if}
</Dialog>
