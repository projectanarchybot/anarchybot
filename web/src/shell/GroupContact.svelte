<script lang="ts">
  import { carry } from '../folders/drag'
  import { useApp } from '../lib/app.svelte'
  import type { ConversationSummary } from '../lib/protocol'
  import { conversationHref } from '../lib/route'
  import { t } from '../lib/texts'
  import Bot from '../ui/Bot.svelte'
  import ContactRow from './ContactRow.svelte'

  type Props = { conversation: ConversationSummary; pinned: boolean }
  let { conversation, pinned }: Props = $props()

  const app = useApp()
  const [first, second] = $derived(app.agentsOf(conversation.agentIds))
  const answering = $derived(
    app.workspace?.live.some((one) => one.conversationId === conversation.id && one.activity.state === 'working') ?? false,
  )
</script>

<ContactRow
  href={conversationHref(conversation.id)}
  current={conversation.id === app.currentId}
  name={conversation.title}
  {answering}
  {pinned}
  unread={app.order.unread?.includes(conversation.id)}
  draggable={app.participates}
  ondragstart={(event) => app.participates && carry(event, conversation.id)}
>
  {#snippet lead()}
    {#if first}<span class="absolute top-0 left-0"><Bot agent={first} size={28} state={app.stateOf(first.id)} /></span>{/if}
    {#if second}<span class="absolute top-4 left-4"><Bot agent={second} size={28} state={app.stateOf(second.id)} /></span>{/if}
  {/snippet}
  <span class="min-w-0 flex-1 truncate text-13 text-muted">
    {#if answering}<span class="sr-only">{t.botState.working}.</span>{/if}
    {conversation.latest}
  </span>
  {#if conversation.waiting}
    <span class="size-2 flex-none rounded-full bg-orange"><span class="sr-only">{t.waitingForYou}</span></span>
  {/if}
</ContactRow>
