<script lang="ts">
  import { untrack } from 'svelte'
  import { narrow, touch, useApp } from '../lib/app.svelte'
  import type { ConversationView } from '../lib/conversation.svelte'
  import { callsIn } from '../lib/mention'
  import { t } from '../lib/texts'
  import Alert from '../ui/Alert.svelte'
  import IconButton from '../ui/IconButton.svelte'
  import Talk from '../voice/Talk.svelte'
  import MentionField from './MentionField.svelte'

  type Props = {
    conversation: ConversationView
    field?: HTMLTextAreaElement
    onsend: (text: string) => void
    /** A recording to be sent as a message. `false` when nothing was understood. */
    onspeak: (recording: File) => Promise<boolean>
    /** Absent when files cannot be attached. */
    onattach?: () => void
  }
  let { conversation, field = $bindable(), onsend, onspeak, onattach }: Props = $props()

  const app = useApp()

  // Told once, and again when someone else is called, not at each letter.
  const calls = $derived(callsIn(conversation.draft))
  $effect(() => {
    if (calls !== undefined) untrack(() => app.typing(conversation, conversation.draft))
  })


  function send() {
    const text = conversation.draft.trim()
    if (text !== '') {
      onsend(text)
      conversation.draft = ''
    }
    field?.focus()
  }

  /** What was dictated joins what was written, to be corrected before it goes. */
  function write(said: string) {
    conversation.draft = conversation.draft === '' ? said : `${conversation.draft.trimEnd()} ${said}`
    // On a touch screen, moving on to the text would open the keyboard.
    if (!touch.current) field?.focus()
  }
</script>

{#if conversation.refused}<Alert>{t.notDelivered(t.refusal[conversation.refused])}</Alert>{/if}
<Talk ondictate={write} {onspeak}>
  {#snippet children(mic, talking)}
    <form
      class={[talking ? 'hidden' : 'flex', 'relative min-h-16 items-end gap-2.5 rounded-[32px] bg-card p-2.5 shadow-[0_6px_20px_#0000000f] outline-1 -outline-offset-1 outline-outline focus-within:outline-2 focus-within:-outline-offset-2 focus-within:outline-blue max-mid:gap-1.5']}
      onsubmit={(event) => {
        event.preventDefault()
        send()
      }}
    >
      <IconButton icon="plus" label={t.attach} size={44} disabled={!onattach} onclick={onattach} />
      <MentionField
        class="my-[11px] max-h-40 min-h-[22px] min-w-0 flex-1 text-16"
        rows={1}
        aria-label={t.ask}
        placeholder={t.ask}
        presentIds={conversation.agentIds}
        activities={conversation.activities}
        bind:value={conversation.draft}
        bind:element={field}
        onsend={send}
      />
      {#if app.voice}{@render mic()}{/if}
      <!-- On a phone, the microphone takes the place of the arrow while there is nothing to send. -->
      {#if !app.voice || !narrow.current || conversation.draft.trim() !== ''}
        <IconButton icon="arrowUp" label={t.send} look="strong" type="submit" size={44} />
      {/if}
    </form>
  {/snippet}
</Talk>
