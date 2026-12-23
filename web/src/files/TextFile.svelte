<script lang="ts">
  import { untrack } from 'svelte'
  import { useApp } from '../lib/app.svelte'
  import { Asking } from '../lib/asking.svelte'
  import { latest } from '../lib/latest.svelte'
  import { t } from '../lib/page-texts'
  import type { ShelfChange, FileEntry, TextFile as Read } from '../lib/protocol'
  import Alert from '../ui/Alert.svelte'
  import Button from '../ui/Button.svelte'

  type Props = { file: FileEntry; rev: string; onchange: (change?: ShelfChange) => void }
  let { file, rev, onchange }: Props = $props()

  const app = useApp()
  const doing = new Asking()

  const read = latest(() => {
    void rev
    const fileId = file.id
    return () => app.ask({ type: 'fileText', fileId })
  })

  /** What is on the screen was written over this one. */
  let base = $state.raw<Read>()
  let draft = $state('')
  let merged = $state(false)
  const changed = $derived(base !== undefined && draft !== base.text)

  function take(text: Read) {
    base = text
    draft = text.text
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

<div class="flex min-h-0 flex-1 flex-col gap-2 px-4 pb-3 max-mid:px-3">
  {#if doing.failure ?? read.failure}<Alert>{doing.failure ?? read.failure}</Alert>{/if}
  {#if merged}<p class="px-1 text-13 text-muted" role="status">{t.shelf.merged}</p>{/if}
  {#if base}
    <textarea class="min-h-0 flex-1 resize-none rounded-[14px] bg-field p-4 text-14 outline-none max-mid:text-16" aria-label={t.shelf.content} readonly={!app.participates} bind:value={draft}></textarea>
    {#if changed}<Button look="strong" class="h-11 self-end px-4.5" disabled={doing.busy} onclick={() => void save()}>{t.shelf.save}</Button>{/if}
  {/if}
</div>
