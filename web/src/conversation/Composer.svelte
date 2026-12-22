<script lang="ts">
  import { untrack } from 'svelte'
  import { narrow, useApp } from '../lib/app.svelte'
  import type { ConversationView } from '../lib/conversation.svelte'
  import { callsIn } from '../lib/mention'
  import { t } from '../lib/texts'
  import Alert from '../ui/Alert.svelte'
  import IconButton from '../ui/IconButton.svelte'
  import MentionField from './MentionField.svelte'

  type Props = {
    conversation: ConversationView
    field?: HTMLTextAreaElement
    onsend: (text: string) => void
    /** Absent when files cannot be attached. */
    onattach?: () => void
  }
  let { conversation, field = $bindable(), onsend, onattach }: Props = $props()

  const app = useApp()

  // Told once, and again when someone else is called, not at each letter.
  const calls = $derived(callsIn(conversation.draft))
  $effect(() => {
    if (calls !== undefined) untrack(() => app.typing(conversation, conversation.draft))
  })

  const size = $derived(narrow.current ? 44 : 40)

  function send() {
    const text = conversation.draft.trim()
    if (text !== '') {
      onsend(text)
      conversation.draft = ''
    }
    field?.focus()
  }
</script>

{#if conversation.refused}<Alert>{t.notDelivered(t.refusal[conversation.refused])}</Alert>{/if}
<form
  class="relative flex min-h-15 items-end gap-2.5 rounded-[30px] bg-card p-2.5 shadow-[0_6px_20px_#0000000f] outline-1 -outline-offset-1 outline-outline focus-within:outline-2 focus-within:-outline-offset-2 focus-within:outline-blue max-mid:gap-1.5 max-mid:bg-panel max-mid:p-2"
  onsubmit={(event) => {
    event.preventDefault()
    send()
  }}
>
  <IconButton icon="paperclip" label={t.attach} {size} disabled={!onattach} onclick={onattach} />
  <MentionField
    class="my-[8.5px] max-h-40 min-h-[23px] min-w-0 flex-1 text-15 max-mid:my-[11px] max-mid:text-16"
    rows={1}
    aria-label={app.simple ? t.askAnything : t.writeToTeamShort}
    placeholder={app.simple ? t.askAnything : narrow.current ? t.writeToTeamShort : t.writeToTeam}
    presentIds={conversation.agentIds}
    activities={conversation.activities}
    bind:value={conversation.draft}
    bind:element={field}
    onsend={send}
  />
  <IconButton icon="arrowUp" label={t.send} look="strong" type="submit" {size} />
</form>
