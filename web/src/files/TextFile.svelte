<script module lang="ts">
  import { lazy } from '../lib/lazy'

  const reader = lazy(() => import('./Reader.svelte'))
</script>

<script lang="ts">
  import { untrack } from 'svelte'
  import { useApp } from '../lib/app.svelte'
  import { Asking } from '../lib/asking.svelte'
  import { latest } from '../lib/latest.svelte'
  import { t } from '../lib/page-texts'
  import type { ShelfChange, FileEntry, TextFile as Read, Workspace } from '../lib/protocol'
  import Alert from '../ui/Alert.svelte'
  import Button from '../ui/Button.svelte'
  import Approval from './Approval.svelte'
  import { titleOf } from './describe'

  type Props = { workspace: Workspace; file: FileEntry; rev: string; reading: boolean; onchange: (change?: ShelfChange) => void }
  let { workspace, file, rev, reading = $bindable(), onchange }: Props = $props()

  const app = useApp()
  const doing = new Asking()

  /** Where the person stopped in this visit, which the file read before does not say yet. */
  let left = $state<number>()
  /** Asked again after a yes or a no was said here. */
  let again = $state(0)
  const read = latest(() => {
    void rev
    void again
    const fileId = file.id
    return () => app.ask({ type: 'fileText', fileId })
  })

  /** What is on the screen was written over this one. */
  let base = $state.raw<Read>()
  let draft = $state('')
  let merged = $state(false)
  /** What is written over: what waits for a yes, or else the file. */
  const written = (text: Read) => text.approval?.pending ?? text.text
  const changed = $derived(base !== undefined && draft !== written(base))

  function take(text: Read) {
    base = text
    draft = written(text)
    onchange(text.history[0])
  }

  // What another wrote comes to the screen only while nothing of the person is unsaved: saving joins the two.
  $effect(() => {
    const text = read.value
    if (text) untrack(() => !changed && take(text))
  })

  async function save() {
    const from = base
    if (!from) return
    await doing.run(async () => {
      const saved = await app.ask({ type: 'saveText', fileId: file.id, text: draft, base: from.version })
      merged = saved.merged
      take(saved)
    })
  }
</script>

{#if base?.approval}
  <Approval {workspace} {file} read={base} onread={() => (reading = true)} onchanged={() => (again += 1)} />
{/if}
<div class="flex min-h-0 flex-1 flex-col gap-2 px-4 pb-3 max-mid:px-3">
  {#if doing.failure ?? read.failure}<Alert>{doing.failure ?? read.failure}</Alert>{/if}
  {#if merged}<p class="px-1 text-13 text-muted" role="status">{t.shelf.merged}</p>{/if}
  {#if base}
    <textarea class="min-h-0 flex-1 resize-none rounded-[14px] bg-field p-4 text-14 outline-none max-mid:text-16" aria-label={t.shelf.content} readonly={!app.participates} bind:value={draft}></textarea>
    {#if changed}<Button look="strong" class="h-11 self-end px-4.5" disabled={doing.busy} onclick={() => void save()}>{t.shelf.save}</Button>{/if}
  {/if}
</div>

{#if reading && base}
  {const shown = $derived(base)}
  {#await reader() then { default: Reader }}
    <Reader
      fileId={file.id}
      title={titleOf(file.name)}
      text={draft}
      place={left ?? shown.place}
      spoken={draft === shown.text}
      onclose={(place) => {
        left = place
        reading = false
      }}
    />
  {/await}
{/if}
