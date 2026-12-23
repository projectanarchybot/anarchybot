<!-- What a conversation with calls shows: each call as its card, with what was said under it when asked for. -->
<script lang="ts">
  import type { Snippet } from 'svelte'
  import { SvelteSet } from 'svelte/reactivity'
  import type { ConversationView, MessageView } from '../lib/conversation.svelte'
  import { thread } from '../lib/thread'
  import CallCard from './CallCard.svelte'

  type Props = { conversation: ConversationView; row: Snippet<[MessageView]> }
  let { conversation, row }: Props = $props()

  /** The calls whose messages are on screen. */
  const opened = new SvelteSet<string>()
  const rows = $derived(thread(conversation.messages, conversation.calls, opened, conversation.hasOlder))
</script>

{#each rows as one (one.call?.id ?? one.message!.id)}
  {#if one.call}
    {const call = $derived(one.call)}
    <CallCard {call} open={opened.has(call.id)} ontoggle={() => (opened.has(call.id) ? opened.delete(call.id) : opened.add(call.id))} />
  {:else}
    {@render row(one.message!)}
  {/if}
{/each}
