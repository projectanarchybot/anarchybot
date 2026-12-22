<script lang="ts">
  import { useApp } from '../lib/app.svelte'
  import { Asking } from '../lib/asking.svelte'
  import { parsePage } from '../lib/markdown'
  import { Refusal, type MemoryPage } from '../lib/protocol'
  import { MEMORY, newId } from '../lib/route'
  import { t } from '../lib/page-texts'
  import Alert from '../ui/Alert.svelte'
  import Button from '../ui/Button.svelte'
  import Confirm from '../ui/Confirm.svelte'
  import Markdown from '../ui/Markdown.svelte'
  import Segmented from '../ui/Segmented.svelte'
  import Unsaved from '../ui/Unsaved.svelte'
  import Difference from './Difference.svelte'
  import PageLink from './PageLink.svelte'

  type Props = {
    /** Absent for a new one. */
    page?: MemoryPage
    suggestedTitle?: string
    /** The pages there are, to know where a link of the preview leads. */
    titles: Map<string, string>
    folders: string[]
    onsaved: (id: string) => void
    oncancel: () => void
  }
  let { page, suggestedTitle = '', titles, folders, onsaved, oncancel }: Props = $props()

  const app = useApp()
  const saving = new Asking()
  const id = $props.id()
  const foldersId = `${id}-folders`

  const fields = (of: MemoryPage) => ({ id: of.id, folder: of.folder, title: of.title, text: of.text, version: of.version })

  /** As it was when the writing began. What changes on the server meanwhile is found out on saving. */
  // svelte-ignore state_referenced_locally
  let saved = $state.raw(page ? fields(page) : { id: newId(), folder: '', title: suggestedTitle, text: '', version: 0 })
  // svelte-ignore state_referenced_locally
  let draft = $state({ ...saved })
  /** The page as someone else left it, when it changed while this one was being written. */
  let theirs = $state.raw<MemoryPage>()
  let mode = $state<'write' | 'preview'>('write')
  let removing = $state(false)

  const dirty = $derived(JSON.stringify(draft) !== JSON.stringify(saved))

  async function save() {
    let done = false
    await saving.run(async () => {
      const written = $state.snapshot(draft)
      try {
        await app.ask({ type: 'putMemoryPage', page: written })
        done = true
        saved = written
        draft = { ...written }
      } catch (error) {
        if (!(error instanceof Refusal && error.reason === 'changed')) throw error
        theirs = await app.ask({ type: 'memoryPage', id: written.id })
      }
    })
    if (done) onsaved(saved.id)
  }

  function keepMine() {
    if (!theirs) return
    draft.version = theirs.version
    theirs = undefined
    void save()
  }

  function takeTheirs() {
    if (!theirs) return
    saved = fields(theirs)
    draft = { ...saved }
    theirs = undefined
  }

  async function remove() {
    removing = false
    const done = await saving.run(() => app.ask({ type: 'removeMemoryPage', id: saved.id }))
    if (!done) return
    // Nothing left to keep from being lost.
    draft = { ...saved }
    location.replace(MEMORY)
  }
</script>

{#snippet wiki(title: string)}<PageLink {title} {titles} />{/snippet}

<form
  class="flex min-h-full flex-col gap-4"
  onsubmit={(event) => {
    event.preventDefault()
    void save()
  }}
>
  {#if saving.failure}<Alert>{saving.failure}</Alert>{/if}
  {#if theirs}
    <div class="flex flex-col gap-3" role="alert">
      <p class="rounded-[14px] bg-orange-soft px-4 py-3 text-orange-ink">{t.memoryPage.meanwhile}</p>
      <Difference before={theirs.text} after={draft.text} label={t.memoryPage.difference} />
      <div class="flex flex-wrap gap-2">
        <Button look="strong" onclick={keepMine}>{t.memoryPage.keepMine}</Button>
        <Button onclick={takeTheirs}>{t.memoryPage.takeTheirs}</Button>
      </div>
    </div>
  {/if}
  <div class="flex flex-wrap gap-3">
    <label class="flex min-w-52 flex-[2] flex-col gap-2 font-medium">
      {t.memoryPage.name}
      <input class="control h-12 font-normal max-mid:text-16" autocomplete="off" required bind:value={draft.title} />
    </label>
    <label class="flex min-w-40 flex-1 flex-col gap-2 font-medium">
      {t.memoryPage.folder}
      <input
        class="control h-12 font-normal max-mid:text-16"
        autocomplete="off"
        list={foldersId}
        placeholder={t.memoryPage.folderHint}
        bind:value={draft.folder}
      />
      <datalist id={foldersId}>
        {#each folders as folder (folder)}<option value={folder}></option>{/each}
      </datalist>
    </label>
  </div>
  <Segmented
    label={t.memoryPage.mode}
    options={[
      { value: 'write', label: t.memoryPage.write },
      { value: 'preview', label: t.memoryPage.preview },
    ]}
    bind:value={mode}
  />
  {#if mode === 'write'}
    <textarea
      class="control min-h-72 flex-1 resize-none py-3 max-mid:text-16"
      aria-label={t.memoryPage.text}
      placeholder={t.memoryPage.textHint}
      bind:value={draft.text}
    ></textarea>
  {:else}
    <div class="min-h-72 flex-1"><Markdown blocks={parsePage(draft.text)} {wiki} /></div>
  {/if}
  <div class="flex flex-none items-center gap-2">
    {#if saved.version > 0}<Button look="quiet" onclick={() => (removing = true)}>{t.remove}</Button>{/if}
    <span class="flex-1"></span>
    <Button onclick={oncancel}>{t.cancel}</Button>
    <Button look="strong" type="submit" aria-busy={saving.busy}>{t.form.save}</Button>
  </div>
</form>

<Unsaved {dirty} />
{#if removing}
  <Confirm
    icon="trash"
    title={t.memoryPage.removeTitle(saved.title)}
    text={t.memoryPage.removeText}
    confirmLabel={t.form.removeConfirm(saved.title)}
    onconfirm={() => void remove()}
    oncancel={() => (removing = false)}
  />
{/if}
