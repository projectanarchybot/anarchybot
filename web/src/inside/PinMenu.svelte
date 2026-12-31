<script lang="ts">
  import { onMount } from 'svelte'
  import { touch, useApp } from '../lib/app.svelte'
  import type { ConversationView } from '../lib/conversation.svelte'
  import EraseDialog, { mayErase, wrote } from '../conversation/EraseDialog.svelte'
  import { linkItems } from '../conversation/linkItems'
  import { photoItems } from '../conversation/photoItems'
  import { lazy } from '../lib/lazy'
  import { t } from '../lib/page-texts'
  import { more } from '../ui/moreIcons'
  import { openOnArrival } from '../ui/openOnArrival'
  import RowMenu from '../ui/RowMenu.svelte'
  import { why } from '../lib/refusal'
  import type { Attachment } from '../lib/protocol'
  import { favouriteItem, pinItem } from './pin'

  /** What can be done with what a person said. `held`: asked for by a held finger. */
  let { conversation, messageId, held }: { conversation: ConversationView; messageId: string; held: boolean } = $props()

  // Only when asked to comment on a photo.
  const markDialog = lazy(() => import('../conversation/MarkDialog.svelte'))

  const app = useApp()
  let menu = $state<ReturnType<typeof RowMenu>>()
  let own = $state<HTMLElement>()
  let copied = $state(false)
  let erasing = $state(false)
  let marking = $state.raw<Attachment>()
  const at = $derived(conversation.messages.findIndex((one) => one.id === messageId))
  const message = $derived(conversation.messages[at])
  // Only the last message of the conversation the person wrote is mended, and never what a bot wrote and was sent on.
  const last = $derived(conversation.messages.slice(at + 1).every((one) => one.agentId !== undefined))
  const mendable = $derived(last && !!message && !message.origin && wrote(app, message))

  function mend() {
    // What waits for an answer is taken back first.
    if (conversation.messages.slice(at + 1).some((one) => one.approval)) conversation.notice = t.said.answerFirst
    else conversation.mending = messageId
  }

  // Said of one's own message in a group of a house with more people, by who tells what they read too.
  const readable = $derived(
    !!conversation.group && !!message && wrote(app, message) && (app.workspace?.people?.length ?? 0) > 1 && !app.workspace?.modes?.find((one) => one.personId === app.person)?.hidesReading,
  )

  const items = $derived([
    ...(mendable ? [{ name: t.said.edit, icon: 'pencil' as const, chosen: mend }] : []),
    { ...favouriteItem(app, conversation, messageId), icon: more.bookmark },
    { ...pinItem(app, conversation, messageId), icon: more.pin },
    ...(readable ? [{ name: t.inGroup.readers, icon: more.eye, chosen: () => void whoRead() }] : []),
    ...(app.participates ? photoItems(conversation, messageId, (photo) => (marking = photo)) : []),
    ...linkItems(conversation.id, messageId, () => (copied = true)),
    ...(mayErase(app, conversation, message) ? [{ name: t.said.erase, icon: 'trash' as const, danger: true, chosen: () => (erasing = true) }] : []),
  ])

  async function whoRead() {
    conversation.notice = undefined
    try {
      const people = await app.ask({ type: 'readers', conversationId: conversation.id, messageId })
      conversation.readers = { messageId, people }
    } catch (error) {
      conversation.notice = why(error)
    }
  }

  export const open = () => menu?.open()

  onMount(() => openOnArrival(held, open, own))
</script>

<span class="contents" bind:this={own}>
  <RowMenu bind:this={menu} label={t.saidOptions} {items} size={32} look="muted" stays={touch.current} onopen={() => (copied = false)} />
</span>
<span class="sr-only" role="status">{copied ? t.kept.linkCopied : ''}</span>
{#if erasing}
  <EraseDialog {conversation} {messageId} onclose={() => (erasing = false)} />
{/if}
{#if marking}
  {#await markDialog() then { default: MarkDialog }}<MarkDialog {conversation} photo={marking} onclose={() => (marking = undefined)} />{/await}
{/if}
