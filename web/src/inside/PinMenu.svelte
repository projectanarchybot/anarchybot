<script lang="ts">
  import { onMount } from 'svelte'
  import { touch, useApp } from '../lib/app.svelte'
  import type { ConversationView } from '../lib/conversation.svelte'
  import EraseDialog, { mayErase, wrote } from '../conversation/EraseDialog.svelte'
  import { linkItems } from '../conversation/linkItems'
  import { t } from '../lib/page-texts'
  import { more } from '../ui/moreIcons'
  import { openOnArrival } from '../ui/openOnArrival'
  import RowMenu from '../ui/RowMenu.svelte'
  import { favouriteItem, pinItem } from './pin'

  /** What can be done with what a person said. `held`: asked for by a held finger. */
  let { conversation, messageId, held }: { conversation: ConversationView; messageId: string; held: boolean } = $props()

  const app = useApp()
  let menu = $state<ReturnType<typeof RowMenu>>()
  let own = $state<HTMLElement>()
  let copied = $state(false)
  let erasing = $state(false)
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

  const items = $derived([
    ...(mendable ? [{ name: t.said.edit, icon: 'pencil' as const, chosen: mend }] : []),
    { ...favouriteItem(app, conversation, messageId), icon: more.bookmark },
    { ...pinItem(app, conversation, messageId), icon: more.pin },
    ...linkItems(conversation.id, messageId, () => (copied = true)),
    ...(mayErase(app, conversation, message) ? [{ name: t.said.erase, icon: 'trash' as const, danger: true, chosen: () => (erasing = true) }] : []),
  ])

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
