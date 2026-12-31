<!-- What a conversation with calls or ended meetings shows: each as its card, with what was said under it when asked for. -->
<script lang="ts">
  import type { Snippet } from 'svelte'
  import { SvelteSet } from 'svelte/reactivity'
  import CallCard from '../calls/CallCard.svelte'
  import type { ConversationView, Held, MessageView } from '../lib/conversation.svelte'
  import { lazy } from '../lib/lazy'
  import type { Attachment, Call } from '../lib/protocol'
  import { thread } from '../lib/thread'
  import Groups from './Groups.svelte'

  type Props = { conversation: ConversationView; row: Snippet<[MessageView]> }
  let { conversation, row: messageRow }: Props = $props()

  const recordCard = lazy(() => import('../meetings/RecordCard.svelte'))
  const recordingCard = lazy(() => import('../calls/RecordingCard.svelte'))

  /** The cards whose messages are on screen. */
  const opened = new SvelteSet<string>()
  const rows = $derived(thread(conversation.messages, conversation.cards, opened, conversation.hasOlder))
  const toggle = (id: string) => (opened.has(id) ? opened.delete(id) : opened.add(id))
</script>

<Groups {rows} groupOf={(one) => one.message?.group} keyOf={(one) => one.card?.id ?? one.message!.id}>
  {#snippet row(one)}
    {#if !one.card}
      {@render messageRow(one.message!)}
    {:else if 'file' in one.card}
      {const file = $derived((one.card as { file: Attachment }).file)}
      {#await recordingCard() then { default: RecordingCard }}
        <RecordingCard {conversation} {file} />
      {/await}
    {:else if 'agentId' in one.card}
      {const call = $derived(one.card as Call)}
      <CallCard {call} open={opened.has(call.id)} ontoggle={() => toggle(call.id)} />
    {:else}
      {const meeting = $derived(one.card as Held)}
      {#await recordCard() then { default: RecordCard }}
        <RecordCard {conversation} {meeting} open={opened.has(meeting.id)} ontoggle={() => toggle(meeting.id)} />
      {/await}
    {/if}
  {/snippet}
</Groups>
