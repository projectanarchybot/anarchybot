<script lang="ts">
  import { lineOf } from '../conversation/describe'
  import { useApp } from '../lib/app.svelte'
  import { atWork, conversationWith } from '../lib/agents'
  import { isMuted } from '../lib/arranged'
  import { comingAt, since } from '../lib/format'
  import { roughNow } from '../lib/clock.svelte'
  import type { Agent, Workspace } from '../lib/protocol'
  import { conversationHref, newConversationHref } from '../lib/route'
  import { STATE_TINTS } from '../lib/state'
  import { t } from '../lib/texts'
  import Bot from '../ui/Bot.svelte'
  import Count from '../ui/Count.svelte'
  import ContactRow from './ContactRow.svelte'

  type Props = { workspace: Workspace; agent: Agent; pinned: boolean }
  let { workspace, agent, pinned }: Props = $props()

  const app = useApp()
  const state = $derived(app.stateOf(agent.id))
  const conversation = $derived(conversationWith(workspace, agent.id))
  const waiting = $derived(workspace.requests.filter((one) => one.agentId === agent.id))
  const working = $derived(atWork(workspace, agent.id))

  /** What it does now, or what it last finished. Its role only where there is nothing to say. */
  const line = $derived.by(() => {
    if (waiting.length === 0 && (agent.pausedUntil ?? 0) > roughNow()) return t.pill.pausedLine(comingAt(agent.pausedUntil!, roughNow()))
    const idle = state === 'listening' && agent.id === app.assistantId
    return lineOf(workspace, agent.id, state, idle ? t.askMe : conversation?.title) ?? (agent.role || t.botState[state])
  })
  const when = $derived.by(() => {
    const at = waiting[0]?.at ?? agent.freeSince
    return at === undefined ? undefined : since(at, roughNow())
  })
</script>

<ContactRow
  href={conversation ? conversationHref(conversation.id) : newConversationHref(agent.id)}
  current={conversation !== undefined && conversation.id === app.currentId}
  name={agent.name}
  {when}
  answering={working !== undefined}
  unread={app.order.unread?.includes(conversation?.id ?? '')}
  {pinned}
  muted={isMuted(app.order, agent.id, roughNow())}
>
  {#snippet lead()}<Bot {agent} size={44} {state} />{/snippet}
  <span class={['min-w-0 flex-1 truncate text-13', STATE_TINTS[state]]}>
    <span class="sr-only">{t.botState[state]}.</span>
    {line}
  </span>
  {#if waiting.length > 0}
    <Count value={waiting.length} solid /><span class="sr-only">{t.waitingForYou}</span>
  {/if}
</ContactRow>
