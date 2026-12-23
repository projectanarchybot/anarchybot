<script lang="ts">
  import { useApp } from '../lib/app.svelte'
  import type { ConversationView } from '../lib/conversation.svelte'
  import { lazy } from '../lib/lazy'
  import type { Agent } from '../lib/protocol'
  import { t } from '../lib/page-texts'
  import RowMenu from '../ui/RowMenu.svelte'
  import { listenTo } from '../voice/listen'

  type Props = { agent: Agent; conversation: ConversationView; messageId: string; listens: boolean }
  let { agent, conversation, messageId, listens }: Props = $props()

  // Only when asked to learn from an answer.
  const learnDialog = lazy(() => import('./LearnDialog.svelte'))

  const app = useApp()
  let learning = $state(false)

  const items = $derived([
    ...(listens ? [{ name: t.voice.listen, chosen: () => listenTo(app, messageId) }] : []),
    // What is not kept leaves nothing behind, so nothing is learned from it.
    ...(app.participates && conversation.title !== '' ? [{ name: t.sharing.learn, chosen: () => (learning = true) }] : []),
  ])
</script>

{#if items.length > 0}
  <!-- With no voice it takes no height, so that the answers stay as tall as they were. -->
  <span class={['flex opacity-0 group-focus-within:opacity-100 group-hover:opacity-100 focus-within:opacity-100', listens ? '-my-2' : '-my-2.5']}>
    <RowMenu label={t.voice.options} size={44} {items} />
  </span>
{/if}
{#if learning}
  {#await learnDialog() then { default: LearnDialog }}
    <LearnDialog {agent} conversationId={conversation.id} {messageId} onclose={() => (learning = false)} />
  {/await}
{/if}
