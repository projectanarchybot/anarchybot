<script module lang="ts">
  import { later } from '../lib/lazy'

  // Opened from the field: it is there before it is likely to be pressed.
  const plusMenu = later(() => import('../inside/PlusMenu.svelte'))
  // Only in a group, when a bot from outside it is named.
  const outsideBot = later(() => import('./OutsideBot.svelte'))
</script>

<script lang="ts">
  import { untrack } from 'svelte'
  import { touch, useApp } from '../lib/app.svelte'
  import type { ConversationView } from '../lib/conversation.svelte'
  import { choosable } from '../lib/agents'
  import { called, callsIn } from '../lib/mention'
  import { CARRIED_MARK } from '../lib/route'
  import { t } from '../lib/texts'
  import FieldForm from '../ui/FieldForm.svelte'
  import IconButton from '../ui/IconButton.svelte'
  import Talk from '../voice/Talk.svelte'
  import HeldBack from './HeldBack.svelte'
  import { heldOf, writtenIn } from './held.svelte'
  import { loadConversing } from './loadConversing'
  import MentionField from './MentionField.svelte'

  type Props = {
    conversation: ConversationView
    field?: HTMLTextAreaElement
    onsend: (text: string) => void
    /** A recording to be sent as a message. `false` when nothing was understood. Absent in a call. */
    onspeak?: (recording: File) => Promise<boolean>
    /** What the "+" opens. Absent in a call. `pick` and `add` are absent when files cannot be attached. */
    plus?: { pick?: (accept?: string, camera?: boolean) => void; add?: (files: File[]) => void }
  }
  let { conversation, field = $bindable(), onsend, onspeak, plus }: Props = $props()

  const app = useApp()
  const held = $derived(heldOf(conversation))

  // What was being written on the page without a lock, once, and off the address.
  const [at = '', carried] = location.hash.split(CARRIED_MARK)
  if (carried !== undefined) {
    history.replaceState(history.state, '', at || '#/')
    // Read this way, what is badly written is no error.
    const written = new URLSearchParams(`t=${carried}`).get('t') ?? ''
    untrack(() => (conversation.draft ||= written))
  }

  // Told once, and again when someone else is called, not at each letter.
  const calls = $derived(callsIn(conversation.draft))
  $effect(() => {
    if (calls !== undefined) untrack(() => app.typing(conversation, conversation.draft))
  })

  /** The one bot from outside the group that is named, which can be asked only this once. */
  const outside = $derived.by(() => {
    if (!plus || !conversation.group || !app.participates || !conversation.draft.includes('@')) return undefined
    const others = choosable(app.workspace?.agents ?? []).filter((one) => !conversation.agentIds.includes(one.id))
    const named = called(others, conversation.draft)
    return named.length === 1 ? named[0] : undefined
  })

  function send() {
    const current = conversation
    const text = current.draft.trim()
    if (held.now) return
    if (text !== '') {
      held.send(text, writtenIn(current, 'draft'), (going) => {
        onsend(going)
        // What was written while the message waited to be looked at stays.
        if (current.draft.trim() === going) current.draft = ''
      })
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

<!-- What the box does by itself, there before much is written. -->
{#await loadConversing() then { Writing }}<Writing {conversation} {field} add={plus?.add} />{/await}
<HeldBack {held} />
<Talk ondictate={write} {onspeak} value={conversation.draft} onvalue={(value) => (conversation.draft = value)}>
  {#snippet children(end, talking)}
    {#if outside && !talking}
      {#await outsideBot() then { default: OutsideBot }}
        <OutsideBot {conversation} agent={outside!} onjoin={send} onasked={() => (conversation.draft = '')} />
      {/await}
    {/if}
    <FieldForm hidden={talking} onsend={send}>
      {#if plus}
        {#await plusMenu()}
          <IconButton icon="plus" label={t.attach} size={44} disabled />
        {:then { default: PlusMenu }}
          <PlusMenu {conversation} {...plus} />
        {/await}
      {:else}
        <IconButton icon="plus" label={t.attach} size={44} disabled />
      {/if}
      <MentionField
        class="my-[11px] max-h-40 min-h-[22px] min-w-0 flex-1 text-16"
        rows={1}
        aria-label={t.ask}
        placeholder={t.ask}
        readonly={held.now !== undefined}
        presentIds={conversation.agentIds}
        activities={conversation.activities}
        bind:value={conversation.draft}
        bind:element={field}
        onsend={send}
      />
      {@render end(conversation.draft.trim() === '')}
    </FieldForm>
  {/snippet}
</Talk>
