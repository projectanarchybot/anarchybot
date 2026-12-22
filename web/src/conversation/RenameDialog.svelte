<script lang="ts">
  import { untrack } from 'svelte'
  import { useApp } from '../lib/app.svelte'
  import type { ConversationView } from '../lib/conversation.svelte'
  import { t } from '../lib/page-texts'
  import Dialog from '../ui/Dialog.svelte'
  import NameField from '../ui/NameField.svelte'

  type Props = { conversation: ConversationView; onclose: () => void }
  let { conversation, onclose }: Props = $props()

  const app = useApp()
  let name = $state(untrack(() => conversation.title))

  function submit() {
    const title = name.trim()
    if (title === '') return
    app.rename(conversation, title)
    onclose()
  }
</script>

<Dialog title={t.conversationMenu.rename} submitLabel={t.form.save} {onclose} onsubmit={submit}>
  <!-- The same most as the server keeps. -->
  <NameField bind:value={name} maxlength={120} />
</Dialog>
