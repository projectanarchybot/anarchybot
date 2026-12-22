<script lang="ts">
  import { doing } from '../conversation/describe'
  import { useApp } from '../lib/app.svelte'
  import { atWork } from '../lib/agents'
  import { since } from '../lib/format'
  import { roughNow } from '../lib/clock.svelte'
  import type { Agent, Workspace } from '../lib/protocol'
  import { conversationHref, newConversationHref } from '../lib/route'
  import { STATE_TINTS } from '../lib/state'
  import { t } from '../lib/texts'
  import Bot from '../ui/Bot.svelte'
  import ContactRow from './ContactRow.svelte'

  type Props = { workspace: Workspace; agent: Agent }
  let { workspace, agent }: Props = $props()

  const app = useApp()
  const state = $derived(app.stateOf(agent.id))
  const conversation = $derived(workspace.conversations.find((one) => one.agentIds.length === 1 && one.agentIds[0] === agent.id))
  const waiting = $derived(workspace.requests.filter((one) => one.agentId === agent.id))
  const working = $derived(atWork(workspace, agent.id))

  /** What it does now, or what it last did. */
  const line = $derived.by(() => {
    if (state === 'waiting') return waiting[0] && t.requestNames[waiting[0].approval.kind]
    if (working?.step) return doing(working.step)
    if (state === 'working' || state === 'thinking') return t.botState[state]
    return conversation?.latest || agent.role || t.botState[state]
  })
  const when = $derived.by(() => {
    if (working) return t.now
    return agent.freeSince === undefined ? undefined : since(agent.freeSince, roughNow())
  })
</script>

<ContactRow
  href={conversation ? conversationHref(conversation.id) : newConversationHref(agent.id)}
  current={conversation !== undefined && conversation.id === app.currentId}
  name={agent.name}
  {when}
>
  {#snippet lead()}<Bot {agent} size={44} {state} />{/snippet}
  <span class={['min-w-0 flex-1 truncate text-13', STATE_TINTS[state]]}>
    <span class="sr-only">{t.botState[state]}.</span>
    {line}
  </span>
  {#if waiting.length > 0}
    <span class="flex h-5.5 min-w-5.5 flex-none items-center justify-center rounded-full bg-orange px-1.5 text-12 font-bold text-[#101214]">
      {waiting.length}<span class="sr-only">{t.waitingForYou}</span>
    </span>
  {/if}
</ContactRow>
