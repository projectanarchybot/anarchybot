<script lang="ts">
  import { narrow, useApp, wide } from '../lib/app.svelte'
  import { Asking } from '../lib/asking.svelte'
  import { roughNow } from '../lib/clock.svelte'
  import { latest } from '../lib/latest.svelte'
  import { t } from '../lib/page-texts'
  import { Refusal, type FileEntry, type FileFolder, type FileThing, type Workspace } from '../lib/protocol'
  import { why } from '../lib/refusal'
  import { APPS, fileHref, newId } from '../lib/route'
  import SectionPage from '../SectionPage.svelte'
  import Alert from '../ui/Alert.svelte'
  import Bot from '../ui/Bot.svelte'
  import BrandMark from '../ui/BrandMark.svelte'
  import { markOf } from '../ui/brands'
  import Button from '../ui/Button.svelte'
  import Icon from '../ui/Icon.svelte'
  import IconButton from '../ui/IconButton.svelte'
  import IconTile from '../ui/IconTile.svelte'
  import NameDialog from '../ui/NameDialog.svelte'
  import { more } from '../ui/moreIcons'
  import RowMenu from '../ui/RowMenu.svelte'
  import Segmented from '../ui/Segmented.svelte'
  import TitledModal from '../ui/TitledModal.svelte'
  import WindowedList from '../ui/WindowedList.svelte'
  import { ICONS, lineOf, sortOf, titleOf } from './describe'
  import LinkDialog from './LinkDialog.svelte'
  import Marked from './Marked.svelte'
  import OpenFile from './OpenFile.svelte'
  import ShareDialog from './ShareDialog.svelte'

  type Props = { workspace: Workspace }
  let { workspace }: Props = $props()

  const app = useApp()
  const doing = new Asking()

  // Derived, so that only another revision asks again. A document is also a thing.
  const rev = $derived(`${workspace.filesRev ?? 0}:${workspace.itemsRev ?? 0}`)
  /** All the files, those opened lately or the favourite ones. */
  let chip = $state<'all' | 'recent' | 'favourite'>('all')
  const recent = $derived(chip === 'recent')

  // Opening a file tells no screen, so the list is asked again when what was opened is shown.
  const all = latest(() => {
    void rev
    void recent
    return () => app.ask({ type: 'files' })
  })

  let words = $state('')
  const found = latest(() => {
    void rev
    const search = words.trim()
    return search === '' ? undefined : () => app.ask({ type: 'files', search })
  }, 150)

  let folderId = $state<string>()
  const marked = $derived(words.trim() === '' && chip !== 'all')
  const folders = $derived(all.value?.folders ?? [])
  const folder = $derived(folders.find((one) => one.id === folderId))
  const isIn = (file: FileEntry, id: string) => file.folder === id || file.shared?.includes(id) === true
  const shown = $derived(
    words.trim() === '' ? (all.value?.files.filter((file) => !folder || isIn(file, folder.id)) ?? []) : (found.value?.files ?? []),
  )
  /** The common folder of the project on screen is made by who takes part, once. */
  const toShare = $derived(app.participates && all.value && !folders.some((one) => one.common === workspace.project?.id) ? workspace.project : undefined)
  /** The folders as a tree read from top to bottom. */
  const tree = $derived.by(() => {
    const under = (parent: string | undefined, depth: number): { folder: FileFolder; depth: number }[] =>
      folders.filter((one) => one.parent === parent).flatMap((one) => [{ folder: one, depth }, ...under(one.id, depth + 1)])
    return under(undefined, 0)
  })

  const openId = $derived(app.route.page === 'files' ? app.route.id : undefined)
  const opened = $derived(openId === undefined ? undefined : (all.value?.files.find((file) => file.id === openId) ?? found.value?.files.find((file) => file.id === openId)))

  /** The pictures the whole screen goes through: those of the list, or all when it is not in it. */
  const pictures = $derived((opened && shown.some((file) => file.id === opened.id) ? shown : (all.value?.files ?? [])).filter((file) => sortOf(file) === 'picture'))

  /** What was opened is kept, and failing to keep it is nothing the person has to know. */
  const record = (thing: FileThing) => void app.ask({ type: 'openedFile', ...thing }).catch(() => {})
  let recorded: string | undefined
  $effect(() => {
    const id = opened?.id
    if (id === undefined || id === recorded) return
    recorded = id
    record({ id, folder: false })
  })

  function choose(id?: string) {
    folderId = id
    chip = 'all'
    if (id !== undefined) record({ id, folder: true })
  }

  const favour = (thing: FileThing, favourite: boolean) =>
    void doing.inTurn(['markFile', thing.id, favourite], () => app.ask({ type: 'markFile', ...thing, favourite }))

  const favouriteItem = (thing: FileThing, favourite = false) => ({
    name: favourite ? t.shelf.unfavourite : t.shelf.favourite,
    icon: more.bookmark,
    chosen: () => favour(thing, !favourite),
  })

  let sharingOf = $state<{ thing: FileThing; name: string }>()
  let linkOf = $state<FileThing>()

  const shareItem = (thing: FileThing, name: string) => ({ name: t.shelf.whoSees, icon: 'users' as const, chosen: () => (sharingOf = { thing, name }) })
  const linkItem = (thing: FileThing) => ({ name: t.shelf.sendLink, icon: more.link, chosen: () => (linkOf = thing) })

  /** Only its own person arranges a folder, and a common one has nobody to say who sees it. */
  function folderItems(one: FileFolder) {
    const thing = { id: one.id, folder: true }
    const own = !one.of && !one.common
    const removed = { name: t.shelf.removeFolder, icon: 'trash' as const, danger: true, chosen: () => void doing.run(() => app.ask({ type: 'removeFileFolder', id: one.id })) }
    return [
      ...(own ? [{ name: t.shelf.renameFolder, icon: 'pencil' as const, chosen: () => (naming = { folder: one }) }] : []),
      favouriteItem(thing, one.favourite),
      ...(one.common ? [] : [shareItem(thing, one.name)]),
      ...(own && app.participates ? [linkItem(thing)] : []),
      ...(own || (one.common && app.participates) ? [removed] : []),
    ]
  }

  /** Only a text can wait for a yes: what is written in it has versions. */
  const approvalItem = (file: FileEntry) => ({ name: t.approval.ask, icon: 'check' as const, chosen: () => void doing.run(() => app.ask({ type: 'askApproval', fileId: file.id })) })

  const itemsOf = (file: FileEntry) => {
    const thing = { id: file.id, folder: false }
    const asks = app.participates && ['text', 'slides'].includes(sortOf(file))
    return [...movesOf(file), favouriteItem(thing, file.favourite), shareItem(thing, titleOf(file.name)), ...(app.participates ? [linkItem(thing)] : []), ...(asks ? [approvalItem(file)] : [])]
  }

  let naming = $state<{ folder?: FileFolder }>()
  let elsewhere = $state<string>()
  let input = $state<HTMLInputElement>()
  /** The big file going in pieces, with how much of it went. */
  let sending = $state<{ name: string; bytes: number; sent: number; stop: AbortController }>()
  /** Those that did not arrive, with why and with what of them the server already has. */
  let stopped = $state.raw<{ file: File; into?: string; id?: string; why: string; final: boolean }[]>([])
  const forget = (file: File) => (stopped = stopped.filter((one) => one.file !== file))

  async function save(name: string) {
    const changed = naming?.folder
    const id = changed?.id ?? newId()
    const parent = changed ? changed.parent : folder?.id
    naming = undefined
    if (await doing.run(() => app.ask({ type: 'putFileFolder', id, name, parent }))) folderId = id
  }

  const move = (file: FileEntry, to?: string) => void doing.inTurn([file.id, to], () => app.ask({ type: 'moveFile', fileId: file.id, folderId: to }))

  const takeFromCommon = (file: FileEntry, from: string) => void doing.run(() => app.ask({ type: 'takeFromCommon', fileId: file.id, folderId: from }))

  /** Nothing is moved into a folder of another person. */
  const movesOf = (file: FileEntry) => [
    ...folders.filter((one) => !one.of && !isIn(file, one.id)).map((one) => ({ name: t.shelf.moveTo(one.name), icon: 'folder' as const, chosen: () => move(file, one.id) })),
    ...(file.folder ? [{ name: t.shelf.takeOut, icon: 'x' as const, chosen: () => move(file) }] : []),
    ...folders.filter((one) => one.common && file.shared?.includes(one.id)).map((one) => ({ name: t.shelf.takeFromCommon, icon: 'x' as const, chosen: () => takeFromCommon(file, one.id) })),
  ]

  /** Says whether the person gave it up, which gives up the ones after it too. */
  async function carry(file: File, into?: string, begun?: string): Promise<boolean> {
    const stop = new AbortController()
    let id = begun
    forget(file)
    await doing.run(async () => {
      let kept: { id: string }
      try {
        const progress = (sent: number) => (sending = { name: file.name, bytes: file.size, sent, stop })
        kept = await app.keepFile(file, { id, signal: stop.signal, begun: (made) => (id = made), progress })
      } catch (error) {
        if (stop.signal.aborted) return
        const reason = error instanceof Refusal ? error.reason : undefined
        const said = { why: reason ? why(error) : t.shelf.dropped, final: reason === 'tooBig' }
        stopped = [...stopped, { file, into, id: reason === 'missing' ? undefined : id, ...said }]
        return
      }
      if (into) await app.ask({ type: 'moveFile', fileId: kept.id, folderId: into })
    })
    sending = undefined
    return stop.signal.aborted
  }

  async function bring(files: File[]) {
    const into = folder?.id
    for (const file of files) if (await carry(file, into)) return
  }
</script>

{#snippet line(name: string, count: number, on: boolean, depth: number, choose: () => void, own?: FileFolder)}
  <li class={['group relative flex h-12 items-center rounded-2xl', on && 'bg-card shadow-[0_1px_3px_#0000001a]']}>
    <button type="button" class="flex size-full min-w-0 items-center gap-3 px-3 text-left" style:padding-left="{12 + depth * 16}px" aria-current={on ? 'true' : undefined} onclick={choose}>
      <Icon name="folder" size={19} class={on ? undefined : 'text-muted'} />
      <span class={['min-w-0 flex-1 truncate max-mid:text-16', on ? 'font-semibold' : 'font-medium']}>{name}</span>
      <span class="text-13 text-muted tabular-nums">{count}</span>
    </button>
    {#if own}
      <span class="absolute right-9 opacity-0 group-hover:opacity-100 focus-within:opacity-100 max-mid:opacity-100">
        <RowMenu label={t.shelf.folderOptions(own.name)} size={32} items={folderItems(own)} />
      </span>
    {/if}
  </li>
{/snippet}

{#snippet side()}
  <label class="flex h-11 flex-none items-center gap-2.5 rounded-full border border-line bg-panel px-3.5 text-muted">
    <Icon name="search" size={17} />
    <input class="min-w-0 flex-1 bg-transparent text-ink outline-none placeholder:text-muted max-mid:text-16" type="search" aria-label={t.shelf.search} placeholder={t.shelf.search} bind:value={words} />
  </label>
  <div class="flex h-9 flex-none items-center px-2.5">
    <h2 class="flex-1 text-13 font-medium text-muted">{t.shelf.yours}</h2>
    <IconButton icon="folderPlus" label={t.shelf.newFolder} size={32} iconSize={17} onclick={() => (naming = {})} />
  </div>
  <ul class="flex flex-col gap-0.5">
    {@render line(t.shelf.all, all.value?.total ?? 0, !folder, 0, () => choose())}
    {#each tree as { folder: one, depth } (one.id)}
      {@render line(one.name, one.count, folder?.id === one.id, depth, () => choose(one.id), one)}
    {/each}
  </ul>
  {#if toShare}
    <button type="button" class="flex h-12 w-full flex-none items-center gap-3 rounded-2xl px-3 text-left" onclick={() => void doing.run(() => app.ask({ type: 'makeCommonFolder', projectId: toShare.id }))}>
      <Icon name="folderPlus" size={19} class="text-muted" />
      <span class="min-w-0 flex-1 truncate font-medium max-mid:text-16">{t.shelf.commonFolder}</span>
      <span class="text-13 text-muted">{t.shelf.makeCommon}</span>
    </button>
  {/if}
  <h2 class="flex h-9 flex-none items-center px-2.5 text-13 font-medium text-muted">{t.shelf.elsewhere}</h2>
  <ul class="flex flex-col gap-0.5">
    {#each [['google-drive', 'Google Drive'], ['onedrive', 'OneDrive']] as const as [brand, place] (brand)}
      <li>
        <button type="button" class="flex h-12 w-full items-center gap-3 rounded-2xl px-3 text-left" onclick={() => (elsewhere = place)}>
          <BrandMark src={markOf(brand)} size={24} />
          <span class="min-w-0 flex-1 truncate font-medium max-mid:text-16">{place}</span>
          <span class="text-13 text-muted">{t.shelf.link}</span>
        </button>
      </li>
    {/each}
  </ul>
{/snippet}

{#snippet bringing()}
  <input
    class="hidden"
    type="file"
    multiple
    bind:this={input}
    onchange={(event) => {
      void bring([...(event.currentTarget.files ?? [])])
      event.currentTarget.value = ''
    }}
  />
  {#if app.participates}
    <Button class="flex h-11 items-center gap-2 px-4.5" disabled={doing.busy} onclick={() => input?.click()}>
      <Icon name="arrowUp" size={16} />{doing.busy ? t.shelf.bringing : t.shelf.bring}
    </Button>
  {/if}
{/snippet}

{#snippet chips()}
  <Segmented
    apart
    label={t.shelf.list}
    options={[
      { value: 'all', label: t.shelf.everything },
      { value: 'recent', label: t.shelf.recent },
      { value: 'favourite', label: t.shelf.favourites },
    ]}
    bind:value={chip}
  />
{/snippet}

{#snippet row(file: FileEntry)}
  {const look = $derived(ICONS[sortOf(file)])}
  <div class={['group relative flex h-16 items-center rounded-[18px]', openId === file.id && 'bg-field']}>
    <a class="flex size-full min-w-0 items-center gap-3 px-3" href={fileHref(file.id)} aria-current={openId === file.id ? 'page' : undefined}>
      <IconTile icon={look.icon} tone={look.tone} size={40} />
      <span class="min-w-0 flex-1">
        <span class="block truncate leading-5 font-semibold">{titleOf(file.name)}</span>
        <span class="block truncate text-13 leading-4.5 text-muted">{lineOf(app, workspace, file, roughNow())}</span>
      </span>
      {#if file.agentId}<Bot agent={app.agent(file.agentId)} size={28} />{/if}
    </a>
    <span class="absolute right-12 opacity-0 group-hover:opacity-100 focus-within:opacity-100 max-mid:opacity-100">
      <RowMenu label={t.shelf.fileOptions(titleOf(file.name))} size={40} items={itemsOf(file)} />
    </span>
  </div>
{/snippet}

{#snippet list()}
  {#if sending}
    <div class="mb-1 flex min-h-11 items-center gap-2 rounded-full bg-field pr-1 pl-3.5 text-13">
      <span class="min-w-0 flex-1 truncate">{sending.name}</span>
      <progress class="h-1.5 w-24 accent-blue" max={sending.bytes || 1} value={sending.sent} aria-label={sending.name}></progress>
      <Button look="quiet" class="h-11 px-3" onclick={() => sending?.stop.abort()}>{t.shelf.cancel}</Button>
    </div>
  {/if}
  {#each stopped as one (one.file)}
    <div class="mb-1 flex min-h-11 flex-wrap items-center gap-x-2 rounded-[22px] bg-field pr-1 pl-3.5 text-13">
      <span class="min-w-0 flex-1 truncate">{one.file.name}</span>
      <span class="order-last basis-full pb-2 text-red-ink" role="alert">{one.why}</span>
      {#if !one.final}<Button look="quiet" class="h-11 px-3" disabled={doing.busy} onclick={() => void carry(one.file, one.into, one.id)}>{t.pill.retry}</Button>{/if}
      <IconButton icon="x" label={t.takeOut(one.file.name)} size={44} onclick={() => forget(one.file)} />
    </div>
  {/each}
  {#if doing.failure ?? all.failure ?? found.failure}<Alert>{doing.failure ?? all.failure ?? found.failure}</Alert>{/if}
  {#if openId !== undefined && all.value && !opened}<p class="px-3 py-2 text-muted" role="status">{t.shelf.gone}</p>{/if}
  {#if marked}
    <Marked {workspace} files={all.value?.files ?? []} {folders} {recent} label={t.shelf.list} onfolder={choose} onfavourite={favour} />
  {:else if all.value && shown.length === 0 && (words.trim() === '' || found.value)}
    <p class="px-3 py-4 text-muted">{words.trim() === '' ? t.shelf.empty : t.shelf.nothingFound}</p>
  {:else}
    <WindowedList items={shown} label={t.shelf.list} gap={2} {row} />
  {/if}
{/snippet}

{#if narrow.current && opened}
  <main class="flex min-h-0 min-w-0 flex-1 flex-col">
    {#key opened.id}<OpenFile {workspace} file={opened} {rev} {pictures} place={folder?.name} alone />{/key}
  </main>
{:else if narrow.current}
  <SectionPage app="arquivos" back={APPS} aside={bringing}>
    <div class="flex h-full flex-col gap-1">
      <div class="flex-none pb-2">{@render chips()}</div>
      {#if !marked}{@render side()}{/if}
      <div class="flex min-h-80 flex-1 flex-col pt-3">{@render list()}</div>
    </div>
  </SectionPage>
{:else}
  <nav class="flex w-69 flex-none flex-col gap-0.5 overflow-y-auto py-1" aria-label={t.apps.arquivos}>{@render side()}</nav>
  <!-- Without room for the three, the open file takes the place of the list. -->
  {#if !opened || wide.current}
    <main class="flex min-h-0 min-w-0 flex-1 flex-col overflow-hidden rounded-[24px] surface">
      <header class="flex flex-none items-center gap-2 px-6 pt-5.5 pb-3.5">
        <h1 class="min-w-0 flex-1 truncate text-[26px] leading-8 font-semibold">{words.trim() !== '' ? t.shelf.search : ((chip === 'all' ? folder?.name : undefined) ?? t.apps.arquivos)}</h1>
        {@render bringing()}
      </header>
      <div class="flex-none px-6 pb-3">{@render chips()}</div>
      <div class="flex min-h-0 flex-1 flex-col px-3 pb-3">{@render list()}</div>
    </main>
  {/if}
  {#if opened}
    <!-- Where it takes the place of the list it is what the page is about. -->
    <svelte:element this={wide.current ? 'aside' : 'main'} class="flex min-h-0 w-118.5 flex-none flex-col max-wide:w-auto max-wide:min-w-0 max-wide:flex-1" aria-label={titleOf(opened.name)}>
      {#key opened.id}<OpenFile {workspace} file={opened} {rev} {pictures} place={folder?.name} alone={!wide.current} />{/key}
    </svelte:element>
  {/if}
{/if}

{#if naming}
  <NameDialog title={naming.folder ? t.shelf.renameFolder : t.shelf.newFolder} name={naming.folder?.name} onclose={() => (naming = undefined)} onsave={(name) => void save(name)} />
{/if}

{#if sharingOf}
  <ShareDialog {workspace} thing={sharingOf.thing} name={sharingOf.name} onclose={() => (sharingOf = undefined)} />
{/if}

{#if linkOf}
  <LinkDialog thing={linkOf} onclose={() => (linkOf = undefined)} />
{/if}

{#if elsewhere}
  <TitledModal title={t.shelf.linkTitle(elsewhere)} onclose={() => (elsewhere = undefined)}>
    <p class="text-muted">{t.shelf.linkMissing(elsewhere)}</p>
    <Button look="strong" class="h-11 self-end px-4.5" onclick={() => (elsewhere = undefined)}>{t.shelf.close}</Button>
  </TitledModal>
{/if}
