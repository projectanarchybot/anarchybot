<script lang="ts">
  import { untrack } from 'svelte'
  import type { ConversationFolder } from '../lib/protocol'
  import { t } from '../lib/page-texts'
  import Dialog from '../ui/Dialog.svelte'

  /** Where a conversation or a bot is kept, and `onmove` with where it is to be: out of every folder without one. */
  type Props = { current?: string; folders: ConversationFolder[]; onmove: (folderId?: string) => void; onclose: () => void }
  let { current = '', folders, onmove, onclose }: Props = $props()

  let chosen = $state(untrack(() => current))

  function move() {
    onmove(chosen || undefined)
    onclose()
  }
</script>

<Dialog title={t.folders.keepIn} submitLabel={t.form.save} {onclose} onsubmit={move}>
  <fieldset class="flex flex-col">
    <legend class="sr-only">{t.folders.keepIn}</legend>
    {#each [{ id: '', name: t.folders.none }, ...folders] as folder (folder.id)}
      <label class="flex min-h-12 items-center gap-3">
        <input type="radio" class="size-5 accent-blue" value={folder.id} bind:group={chosen} />
        <span class="min-w-0 truncate">{folder.name}</span>
      </label>
    {/each}
  </fieldset>
</Dialog>
