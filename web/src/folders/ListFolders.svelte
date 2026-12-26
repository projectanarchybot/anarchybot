<script module lang="ts">
  /** Lets one thing of the list be picked up, and others be let go before it. */
  export type Grip = (id: string) => (element: HTMLElement) => () => void
</script>

<script lang="ts">
  import type { Snippet } from 'svelte'
  import { SvelteSet } from 'svelte/reactivity'
  import { takesDrop } from '../lib/drop'
  import { t } from '../lib/page-texts'
  import type { FolderChange, ListFolder } from '../lib/protocol'
  import { remembered } from '../lib/storage'
  import Confirm from '../ui/Confirm.svelte'
  import Icon from '../ui/Icon.svelte'
  import { more } from '../ui/moreIcons'
  import NameDialog from '../ui/NameDialog.svelte'
  import RowMenu from '../ui/RowMenu.svelte'
  import { dragged } from './drag'

  type Props = {
    kind: 'routines' | 'automations'
    folders: ListFolder[]
    /** Everything of the list, in its order. */
    ids: string[]
    onchange: (change: FolderChange) => void
    /** Draws the things of these ids, each to be picked up with `grip`, held by a folder or loose. */
    rows: Snippet<[string[], Grip, boolean]>
  }
  let { kind, folders, ids, onchange, rows }: Props = $props()

  // svelte-ignore state_referenced_locally
  const mime = `application/x-anarchy-${kind}`
  const things = dragged(mime)

  const inside = (folder: ListFolder) => folder.items.filter((id) => ids.includes(id))
  const loose = $derived(ids.filter((id) => !folders.some((folder) => folder.items.includes(id))))

  const grip: Grip = (id) => (element) => {
    element.draggable = true
    const events = new AbortController()
    element.addEventListener('dragstart', (event) => things.carry(event, id), { signal: events.signal })
    takesDrop(
      element,
      mime,
      (data) => {
        const item = data.getData(mime)
        if (item !== id) onchange({ do: 'file', item, folder: folders.find((one) => one.items.includes(id))?.id, before: id })
      },
      events.signal,
    )
    return () => events.abort()
  }

  /** Which ones are shut is of this device alone. */
  const shut = new SvelteSet<string>()
  const key = (id: string) => `list-folder:${id}`
  $effect.pre(() => {
    for (const { id } of folders) if (remembered.read(key(id))) shut.add(id)
  })

  function turn(id: string) {
    const shutting = !shut.has(id)
    if (shutting) shut.add(id)
    else shut.delete(id)
    remembered.write(key(id), shutting ? 'shut' : undefined)
  }

  let renaming = $state.raw<ListFolder>()
  let removing = $state.raw<ListFolder>()

  /** A folder goes one place up or down among the others. */
  function step(at: number, by: 1 | -1) {
    onchange({ do: 'move', id: folders[at]!.id, before: folders[by < 0 ? at - 1 : at + 2]?.id })
  }

  const actions = (folder: ListFolder, at: number) => [
    { name: t.folders.rename, icon: 'pencil' as const, chosen: () => (renaming = folder) },
    ...(at > 0 ? [{ name: t.listFolders.up, icon: 'arrowUp' as const, chosen: () => step(at, -1) }] : []),
    ...(at < folders.length - 1 ? [{ name: t.listFolders.down, icon: more.arrowDown, chosen: () => step(at, 1) }] : []),
    { name: t.folders.remove, icon: 'trash' as const, danger: true, chosen: () => (removing = folder) },
  ]
</script>

<!-- The folders of the person, each over what it holds, and then what is in none. -->
{#each folders as folder, at (folder.id)}
  {const open = $derived(!shut.has(folder.id))}
  {const held = $derived(inside(folder))}
  <section class="flex flex-col gap-2 [&+section]:border-t [&+section]:border-line [&+section]:pt-2" aria-label={folder.name}>
    <div class="flex items-center gap-1 rounded-[20px] data-dropping:bg-blue-soft" {@attach things.takes((item) => onchange({ do: 'file', item, folder: folder.id }))}>
      <button type="button" class="flex min-h-12 min-w-0 flex-1 items-center gap-3 rounded-[20px] px-2 text-left" aria-expanded={open} onclick={() => turn(folder.id)}>
        <Icon name="folder" color="yellow" size={32} />
        <span class="min-w-0 flex-1 truncate text-15 font-semibold">{folder.name}</span>
        <span class="text-13 text-muted tabular-nums">{held.length}</span>
        <Icon name={open ? 'chevronDown' : more.chevronRight} size={16} class="flex-none text-muted" />
      </button>
      <RowMenu label={t.folders.more(folder.name)} size={44} items={actions(folder, at)} />
    </div>
    {#if open}
      {#if held.length > 0}{@render rows(held, grip, true)}{:else}<p class="px-2 text-13 text-muted">{t.listFolders.empty}</p>{/if}
    {/if}
  </section>
{/each}
{#if loose.length > 0}{@render rows(loose, grip, false)}{/if}

{#if renaming}
  {const folder = $derived(renaming)}
  <NameDialog
    title={t.folders.rename}
    name={folder.name}
    onclose={() => (renaming = undefined)}
    onsave={(name) => {
      onchange({ do: 'save', id: folder.id, name })
      renaming = undefined
    }}
  />
{/if}
{#if removing}
  {const folder = $derived(removing)}
  <Confirm
    icon="trash"
    title={t.folders.removeTitle(folder.name)}
    text={t.listFolders.removeText}
    confirmLabel={t.folders.remove}
    onconfirm={() => {
      onchange({ do: 'remove', id: folder.id })
      removing = undefined
    }}
    oncancel={() => (removing = undefined)}
  />
{/if}
