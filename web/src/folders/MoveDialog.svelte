<script lang="ts">
  import { untrack } from 'svelte'
  import { useApp } from '../lib/app.svelte'
  import type { ConversationFolder } from '../lib/protocol'
  import { t } from '../lib/page-texts'
  import Dialog from '../ui/Dialog.svelte'

  type Props = { conversationId: string; folders: ConversationFolder[]; onclose: () => void }
  let { conversationId, folders, onclose }: Props = $props()

  const app = useApp()
  let chosen = $state(untrack(() => app.workspace?.conversations.find((one) => one.id === conversationId)?.folderId ?? ''))

  function move() {
    app.moveConversation(conversationId, chosen || undefined)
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
