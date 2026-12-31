<script lang="ts">
  import { useApp } from '../lib/app.svelte'
  import { roughNow } from '../lib/clock.svelte'
  import { capitalized, minutesSince } from '../lib/page-format'
  import { t } from '../lib/page-texts'
  import type { FileEntry, FileFolder, FileThing, Workspace } from '../lib/protocol'
  import { fileHref } from '../lib/route'
  import IconButton from '../ui/IconButton.svelte'
  import IconTile from '../ui/IconTile.svelte'
  import { more } from '../ui/moreIcons'
  import WindowedList from '../ui/WindowedList.svelte'
  import { authorName, dayWord, ICONS, sortOf } from './describe'

  /** The files and folders opened lately, the latest first, or the favourite ones. */
  type Props = {
    workspace: Workspace
    files: FileEntry[]
    folders: FileFolder[]
    recent: boolean
    label: string
    onfolder: (id: string) => void
    onfavourite: (thing: FileThing, favourite: boolean) => void
  }
  let { workspace, files, folders, recent, label, onfolder, onfavourite }: Props = $props()

  const app = useApp()

  const MOST_RECENT = 20

  type One = { id: string; at: number; file?: FileEntry; folder?: FileFolder }

  /** When what is in a folder was last changed. */
  const changed = (folder: string) =>
    files.reduce((latest, one) => (one.folder === folder || one.shared?.includes(folder) ? Math.max(latest, one.at) : latest), 0)

  const marked = $derived.by(() => {
    const wanted = (one: FileEntry | FileFolder) => (recent ? one.openedAt !== undefined : one.favourite === true)
    const list: (One & { opened: number })[] = [
      ...files.filter(wanted).map((file) => ({ id: file.id, at: file.at, opened: file.openedAt ?? 0, file })),
      ...folders.filter(wanted).map((folder) => ({ id: folder.id, at: changed(folder.id), opened: folder.openedAt ?? 0, folder })),
    ]
    return recent ? list.sort((a, b) => b.opened - a.opened).slice(0, MOST_RECENT) : list.sort((a, b) => b.at - a.at)
  })

  function when(at: number): string {
    const now = roughNow()
    return now - at < 3_600_000 ? t.shelf.minutesAgo(minutesSince(at, now)) : dayWord(at, now)
  }

  function lineOf({ at, file, folder }: One): string {
    if (folder) return [t.shelf.fileCount(folder.count), ...(at ? [when(at)] : [])].join(', ')
    const by = file!.changedBy
    const author = authorName(app, workspace, by?.person, by ? by.agent : file!.agentId)
    return `${capitalized(author)}, ${when(at)}`
  }
</script>

{#snippet words(name: string, sub: string)}
  <span class="min-w-0 flex-1 text-left">
    <span class="block truncate leading-5 font-semibold">{name}</span>
    <span class="block truncate text-13 leading-4.5 text-muted">{sub}</span>
  </span>
{/snippet}

{#snippet row(one: One)}
  {const favourite = $derived((one.file ?? one.folder)!.favourite === true)}
  <div class="flex h-16 items-center gap-1 pr-1">
    {#if one.file}
      {const look = $derived(ICONS[sortOf(one.file)])}
      <a class="flex size-full min-w-0 items-center gap-3 rounded-[18px] px-3" href={fileHref(one.id)}>
        <IconTile icon={look.icon} tone={look.tone} size={36} />
        {@render words(one.file.name, lineOf(one))}
      </a>
    {:else}
      <button type="button" class="flex size-full min-w-0 items-center gap-3 rounded-[18px] px-3" onclick={() => onfolder(one.id)}>
        <IconTile icon="folder" tone="yellow" size={36} />
        {@render words(one.folder!.name, lineOf(one))}
      </button>
    {/if}
    <IconButton
      icon={more.bookmark}
      label={favourite ? t.shelf.unfavourite : t.shelf.favourite}
      look={favourite ? 'tinted' : 'bare'}
      size={44}
      onclick={() => onfavourite({ id: one.id, folder: !one.file }, !favourite)}
    />
  </div>
{/snippet}

{#if marked.length === 0}
  <p class="px-3 py-4 text-muted">{t.shelf.empty}</p>
{:else}
  <WindowedList items={marked} {label} gap={2} {row} />
{/if}
