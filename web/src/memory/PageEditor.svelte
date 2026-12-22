<script lang="ts">
  import { useApp } from '../lib/app.svelte'
  import { Editing } from '../lib/editing.svelte'
  import type { MemoryPage } from '../lib/protocol'
  import { MEMORY, newId } from '../lib/route'
  import { t } from '../lib/page-texts'
  import EditorForm from '../ui/EditorForm.svelte'
  import MarkdownField from '../ui/MarkdownField.svelte'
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
  const id = $props.id()
  const foldersId = `${id}-folders`

  const fields = (of: MemoryPage) => ({ id: of.id, folder: of.folder, title: of.title, text: of.text, version: of.version })

  // What changes on the server meanwhile is found out on saving.
  // svelte-ignore state_referenced_locally
  const editing = new Editing(
    { saved: page ? fields(page) : { id: newId(), folder: '', title: suggestedTitle, text: '', version: 0 } },
    {
      put: (written) => app.ask({ type: 'putMemoryPage', page: written }),
      get: (written) => app.ask({ type: 'memoryPage', id: written.id }),
      fields,
    },
  )

  async function remove() {
    if (await editing.remove(() => app.ask({ type: 'removeMemoryPage', id: editing.saved.id }))) location.replace(MEMORY)
  }
</script>

{#snippet wiki(title: string)}<PageLink {title} {titles} />{/snippet}

<EditorForm
  {editing}
  meanwhile={{ note: t.memoryPage.meanwhile, label: t.memoryPage.difference }}
  removal={editing.saved.version > 0
    ? { title: t.memoryPage.removeTitle(editing.saved.title), text: t.memoryPage.removeText, confirmLabel: t.form.removeConfirm(editing.saved.title) }
    : undefined}
  onsaved={() => onsaved(editing.saved.id)}
  onremove={() => void remove()}
  {oncancel}
>
  <div class="flex flex-wrap gap-3">
    <label class="flex min-w-52 flex-[2] flex-col gap-2 font-medium">
      {t.memoryPage.name}
      <input class="control h-12 font-normal max-mid:text-16" autocomplete="off" required bind:value={editing.draft.title} />
    </label>
    <label class="flex min-w-40 flex-1 flex-col gap-2 font-medium">
      {t.memoryPage.folder}
      <input
        class="control h-12 font-normal max-mid:text-16"
        autocomplete="off"
        list={foldersId}
        placeholder={t.memoryPage.folderHint}
        bind:value={editing.draft.folder}
      />
      <datalist id={foldersId}>
        {#each folders as folder (folder)}<option value={folder}></option>{/each}
      </datalist>
    </label>
  </div>
  <MarkdownField label={t.memoryPage.text} placeholder={t.memoryPage.textHint} bind:value={editing.draft.text} {wiki} />
</EditorForm>
