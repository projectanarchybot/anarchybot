<script lang="ts">
  import { lineOf } from '../conversation/describe'
  import { useApp } from '../lib/app.svelte'
  import { atWork, conversationWith } from '../lib/agents'
  import { isMuted } from '../lib/arranged'
  import { comingAt, since } from '../lib/format'
  import { roughNow } from '../lib/clock.svelte'
  import type { Agent, Workspace } from '../lib/protocol'
  import { conversationHref, newConversationHref } from '../lib/route'
  import { t } from '../lib/texts'
  import Bot, { BODIES } from '../ui/Bot.svelte'
  import Count from '../ui/Count.svelte'
  import Dots from '../ui/Dots.svelte'
  import ContactRow from './ContactRow.svelte'
  import { botShadow } from './parts'

  type Props = { workspace: Workspace; agent: Agent; pinned: boolean }
  let { workspace, agent, pinned }: Props = $props()

  const app = useApp()
  const state = $derived(app.stateOf(agent.id))
  const conversation = $derived(conversationWith(workspace, agent.id))
  const waiting = $derived(workspace.requests.filter((one) => one.agentId === agent.id))
  const working = $derived(atWork(workspace, agent.id))
  const main = $derived(agent.id === app.assistantId)
  const role = $derived(agent.role || (main ? t.mainBot : ''))

  /** What it does now, or what it last finished. */
  const line = $derived.by(() => {
    if (waiting.length === 0 && (agent.pausedUntil ?? 0) > roughNow()) return t.pill.pausedLine(comingAt(agent.pausedUntil!, roughNow()))
    const idle = state === 'listening' && main
    return lineOf(workspace, agent.id, state, idle ? t.askMe : conversation?.title)
  })
  const hint = $derived.by(() => {
    const at = waiting[0]?.at ?? agent.freeSince
    return [line ?? t.botState[state], at === undefined ? undefined : since(at, roughNow())].filter(Boolean).join(' · ')
  })
</script>

<ContactRow
  href={conversation ? conversationHref(conversation.id) : newConversationHref(agent.id)}
  current={conversation !== undefined && conversation.id === app.currentId}
  name={agent.name}
  {hint}
  unread={app.order.unread?.includes(conversation?.id ?? '')}
  {pinned}
  muted={isMuted(app.order, agent.id, roughNow())}
>
  {#snippet lead()}
    <span class="relative flex flex-none">
      {#await botShadow() then { default: BotShadow }}<BotShadow shape={BODIES[agent.shape]} color="var(--{agent.color})" {state} freeSince={agent.freeSince} />{/await}
      <span class="relative flex"><Bot {agent} size={36} {state} /></span>
    </span>
  {/snippet}
  <span class="sr-only">{t.botState[state]}. {line}</span>
  {#if waiting.length > 0}
    <Count value={waiting.length} solid /><span class="sr-only">{t.waitingForYou}</span>
  {:else if working !== undefined}
    <span class="flex-none" data-when><Dots size={5} class="py-1 text-green-ink" /></span>
  {:else}
    <!-- Gives way to the name, which is what tells one bot from another. -->
    <span class="max-w-24 min-w-0 shrink-[100] truncate text-13 text-muted" data-when>{role}</span>
  {/if}
</ContactRow>
