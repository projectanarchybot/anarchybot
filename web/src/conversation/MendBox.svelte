<script lang="ts">
  import { onMount } from 'svelte'
  import { useApp } from '../lib/app.svelte'
  import { Asking } from '../lib/asking.svelte'
  import type { ConversationView, MessageView } from '../lib/conversation.svelte'
  import { t } from '../lib/page-texts'
  import { newId } from '../lib/route'
  import Alert from '../ui/Alert.svelte'
  import Button from '../ui/Button.svelte'
  import MessageField from '../ui/MessageField.svelte'

  /** The person's last message opened where it was said, to be mended and sent again. */
  let { conversation, message }: { conversation: ConversationView; message: MessageView } = $props()

  const app = useApp()
  const asking = new Asking()
  // What is typed begins as what was said, and is this box's from then on.
  // svelte-ignore state_referenced_locally
  let text = $state(message.plainText)
  let field = $state<HTMLTextAreaElement>()

  function leave() {
    const row = field?.closest<HTMLElement>('article')
    conversation.mending = undefined
    row?.focus({ preventScroll: true })
  }

  async function again() {
    const said = text.trim()
    if (!said) return
    const sent = await asking.run(() =>
      app.ask({ type: 'mend', conversationId: conversation.id, messageId: message.id, message: { id: newId(), text: said } }),
    )
    if (sent) conversation.mending = undefined
  }

  onMount(() => {
    field?.focus()
    field?.setSelectionRange(text.length, text.length)
  })
</script>

<div class="flex w-full max-w-[500px] flex-col gap-2 self-end">
  <div class="flex flex-col gap-3 rounded-[22px] border border-blue bg-field p-3.5">
    <MessageField
      bind:value={text}
      bind:element={field}
      onsend={again}
      onkeydown={(event) => event.key === 'Escape' && leave()}
      class="max-h-[40vh] w-full bg-transparent text-15 leading-6 max-mid:text-16"
      aria-label={t.said.field}
    />
    <div class="flex items-center justify-end gap-2">
      <Button look="quiet" class="h-11 px-4.5" onclick={leave}>{t.cancel}</Button>
      <Button look="strong" class="h-11 px-4.5" aria-busy={asking.busy} onclick={text.trim() ? again : undefined}>{t.said.again}</Button>
    </div>
  </div>
  {#if asking.failure}<Alert>{asking.failure}</Alert>{/if}
  <p class="text-14 text-muted">{t.said.keptNote}</p>
</div>
