<script module lang="ts">
  import { lazy } from '../lib/lazy'

  // Few messages carry a piece of the screen.
  const screenPiece = lazy(() => import('./ScreenPiece.svelte'))
</script>

<script lang="ts">
  import { untrack } from 'svelte'
  import { touch, useApp } from '../lib/app.svelte'
  import type { ConversationView } from '../lib/conversation.svelte'
  import { callsIn } from '../lib/mention'
  import { t } from '../lib/texts'
  import Alert from '../ui/Alert.svelte'
  import { hangOver } from '../ui/hang'
  import IconButton from '../ui/IconButton.svelte'
  import { more } from '../ui/moreIcons'
  import RowMenu from '../ui/RowMenu.svelte'
  import Talk from '../voice/Talk.svelte'
  import MentionField from './MentionField.svelte'

  type Props = {
    conversation: ConversationView
    field?: HTMLTextAreaElement
    onsend: (text: string) => void
    /** A recording to be sent as a message. `false` when nothing was understood. Absent in a call. */
    onspeak?: (recording: File) => Promise<boolean>
    /** Absent when files cannot be attached. */
    onattach?: () => void
    /** Takes what was made here to be attached. */
    onadd?: (files: File[]) => void
  }
  let { conversation, field = $bindable(), onsend, onspeak, onattach, onadd }: Props = $props()

  let cropping = $state(false)
  // Where the screen can be shared, which a phone does not do.
  const screens = $derived(!touch.current && navigator.mediaDevices !== undefined && 'getDisplayMedia' in navigator.mediaDevices)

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
  {#snippet children(end, talking)}
    <form
      class={[talking ? 'hidden' : 'flex', 'relative min-h-16 items-end gap-2.5 rounded-[32px] bg-card p-2.5 shadow-[0_6px_20px_#0000000f] outline-1 -outline-offset-1 outline-outline focus-within:outline-2 focus-within:-outline-offset-2 focus-within:outline-blue max-mid:gap-1.5']}
      onsubmit={(event) => {
        event.preventDefault()
        send()
      }}
    >
      {#if screens && onattach && onadd}
        <RowMenu
          label={t.attach}
          icon="plus"
          size={44}
          place={hangOver}
          onopen={() => void screenPiece()}
          items={[
            { name: t.attachFiles, icon: 'folder', chosen: onattach },
            { name: t.attachScreen, icon: more.monitor, chosen: () => (cropping = true) },
          ]}
        />
      {:else}
        <IconButton icon="plus" label={t.attach} size={44} disabled={!onattach} onclick={onattach} />
      {/if}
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
      {@render end(conversation.draft.trim() === '')}
    </form>
  {/snippet}
</Talk>

{#if cropping && onadd}
  {#await screenPiece() then { default: ScreenPiece }}<ScreenPiece onclose={() => (cropping = false)} onuse={(file) => onadd([file])} />{/await}
{/if}
