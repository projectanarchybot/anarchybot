<script module lang="ts">
  import { lazy } from '../lib/lazy'

  // Each comes only when a file of its kind is opened.
  const slideDeck = lazy(() => import('./slides/Slides.svelte'))
  const whiteboard = lazy(() => import('./board/Board.svelte'))
</script>

<script lang="ts">
  import { tongueOf } from '../lib/tongue'
  import { useApp } from '../lib/app.svelte'
  import { Asking } from '../lib/asking.svelte'
  import { roughNow } from '../lib/clock.svelte'
  import { timeOfDay } from '../lib/format'
  import { fileSize } from '../lib/page-format'
  import { t } from '../lib/page-texts'
  import type { ShelfChange, FileEntry, Workspace } from '../lib/protocol'
  import { FILES, fileHref } from '../lib/route'
  import Alert from '../ui/Alert.svelte'
  import Button from '../ui/Button.svelte'
  import IconButton from '../ui/IconButton.svelte'
  import { more } from '../ui/moreIcons'
  import TitledModal from '../ui/TitledModal.svelte'
  import AskChange from './AskChange.svelte'
  import ChangesDialog from './ChangesDialog.svelte'
  import { addressOf, authorName, dayWord, lineOf, screenAddressOf, sortOf, titleOf } from './describe'
  import Sheet from './Sheet.svelte'
  import TextFile from './TextFile.svelte'
  import Viewer from './Viewer.svelte'

  /** `pictures` and `place` are what the whole screen goes through, and what it is called. */
  type Props = { workspace: Workspace; file: FileEntry; rev: string; pictures: FileEntry[]; place?: string; alone?: boolean }
  let { workspace, file, rev, pictures, place, alone = false }: Props = $props()

  const app = useApp()
  const doing = new Asking()

  const sort = $derived(sortOf(file))
  const address = $derived(addressOf(file))

  /** The latest change, told by what shows the content. */
  let latestChange = $state<ShelfChange>()
  let chosen = $state('')
  let history = $state<ShelfChange[]>()
  let viewing = $state(false)
  let comparing = $state(false)
  let reading = $state(false)
  /** The kinds whose changes are kept and can be gone back to. */
  const versioned = $derived(sort === 'sheet' || sort === 'text' || sort === 'slides')

  const whoOf = (change: ShelfChange) => authorName(app, workspace, change.person, change.agent)

  const said = $derived.by(() => {
    if (!latestChange) return lineOf(app, workspace, file, roughNow())
    const now = roughNow()
    const at = latestChange.at
    const when = now - at < 60_000 ? t.shelf.savedNow : `${dayWord(at, now)}, ${timeOfDay(at)}`
    return t.shelf.saved(when, whoOf(latestChange))
  })

  async function showHistory() {
    await doing.run(async () => {
      history = await app.ask({ type: 'fileChanges', fileId: file.id })
    })
  }

  async function change(work: () => Promise<unknown>) {
    if (!(await doing.run(work))) return
    history = undefined
    comparing = false
  }

  /** The latest change of a text, and what was before it: 0 is the text as it arrived. */
  function compare() {
    comparing = true
    void showHistory()
  }

  const undo = () => change(() => app.ask({ type: 'undoCell', fileId: file.id, comma: tongueOf(t.language) !== 'en' }))
  const restore = (seq: number) => change(() => app.ask({ type: 'restoreText', fileId: file.id, seq }))
</script>

<!-- The file open beside the list: what it is called, what was last done to it, and its content. -->
<div class="flex min-h-0 flex-1 flex-col overflow-hidden mid:rounded-[24px] mid:surface">
  <header class="flex flex-none items-center gap-1.5 px-5 pt-5 pb-3.5 max-mid:flex-wrap max-mid:px-3 max-mid:pt-3">
    <div class="min-w-0 flex-1">
      <svelte:element this={alone ? 'h1' : 'h2'} class="truncate text-18 font-semibold">{titleOf(file.name)}</svelte:element>
      <p class="truncate text-13 leading-4.5 text-muted">{said}</p>
    </div>
    <!-- On a phone it has a line of its own, so that the name of the file stays whole. -->
    {#if sort === 'text' && latestChange}<Button look="quiet" class="h-11 flex-none px-3.5 max-mid:order-last max-mid:w-full" onclick={compare}>{t.fileDiff.see}</Button>{/if}
    {#if sort === 'text'}<IconButton icon="bookOpen" label={t.approval.read} size={44} onclick={() => (reading = true)} />{/if}
    {#if versioned}<IconButton icon={more.history} label={t.shelf.versions} size={44} onclick={() => void showHistory()} />{/if}
    <IconButton icon={more.download} label={t.shelf.download} size={44} href={address} />
    <IconButton icon="x" label={t.shelf.close} size={44} href={FILES} />
  </header>
  {#if doing.failure}<Alert class="mx-4 mb-2">{doing.failure}</Alert>{/if}

  {#if sort === 'sheet'}
    <Sheet {file} {rev} onchange={(change) => (latestChange = change)} onchoose={(cells) => (chosen = cells)} oncopy={(id) => (location.hash = fileHref(id))} />
  {:else if sort === 'text'}
    <TextFile {workspace} {file} {rev} bind:reading onchange={(change) => (latestChange = change)} />
  {:else if sort === 'slides'}
    {#await slideDeck() then { default: Slides }}<Slides {workspace} {file} {rev} onchoose={(slide) => (chosen = slide)} />{/await}
  {:else if sort === 'board'}
    {#await whiteboard() then { default: Board }}<Board {workspace} {file} />{/await}
  {:else if sort === 'picture'}
    <div class="flex min-h-0 flex-1 p-4">
      <button type="button" class="flex size-full min-h-0 cursor-zoom-in items-center justify-center overflow-auto" aria-label={t.shelf.wholeScreen(titleOf(file.name))} onclick={() => (viewing = true)}>
        <img class="max-h-full max-w-full rounded-[14px]" src={screenAddressOf(file)} alt={titleOf(file.name)} />
      </button>
    </div>
  {:else}
    <div class="flex flex-1 flex-col items-start gap-3 px-5 py-4">
      <p class="break-all">{file.name}</p>
      <p class="text-muted">{fileSize(file.bytes)}</p>
    </div>
  {/if}

  {#if versioned && file.conversationId && app.participates}
    <AskChange {file} cells={chosen} conversationId={file.conversationId} />
  {/if}
</div>

{#if viewing}
  <Viewer pictures={pictures.some((one) => one.id === file.id) ? pictures : [file]} start={file.id} title={place} onclose={() => (viewing = false)} />
{/if}

{#if comparing && history?.[0]}
  {const last = $derived(history[0]!)}
  <ChangesDialog
    title={titleOf(file.name)}
    before={last.before}
    after={last.after}
    note={t.fileDiff.note(whoOf(last), `${dayWord(last.at, roughNow())}, ${timeOfDay(last.at)}`)}
    onrestore={app.participates ? () => void restore(history?.[1]?.seq ?? 0) : undefined}
    onclose={() => ((comparing = false), (history = undefined))}
  />
{:else if history && !comparing}
  <TitledModal title={t.shelf.versions} onclose={() => (history = undefined)}>
    {#if history.length === 0}<p class="text-muted">{t.shelf.noVersions}</p>{/if}
    <ul class="flex min-h-0 flex-col gap-2 overflow-y-auto">
      {#each history as one (one.seq)}
        <li class="flex items-center gap-3">
          <div class="min-w-0 flex-1">
            <p class="truncate">{one.cell ? `${one.cell}: ${t.shelf.was(one.before, one.after)}` : whoOf(one)}</p>
            <p class="text-13 text-muted">{one.cell ? `${whoOf(one)}, ` : ''}{dayWord(one.at, roughNow())}, {timeOfDay(one.at)}</p>
          </div>
          {#if !one.cell && app.participates && one !== history[0]}<Button class="h-11 px-4" onclick={() => void restore(one.seq)}>{t.shelf.backTo}</Button>{/if}
        </li>
      {/each}
    </ul>
    {#if app.participates && history.length > 0}
      {#if sort === 'sheet'}
        <Button class="h-11 self-end px-4.5" disabled={doing.busy} onclick={() => void undo()}>{t.shelf.undo}</Button>
      {:else}
        <Button class="h-11 self-end px-4.5" disabled={doing.busy} onclick={() => void restore(0)}>{t.shelf.asItArrived}</Button>
      {/if}
    {/if}
  </TitledModal>
{/if}
