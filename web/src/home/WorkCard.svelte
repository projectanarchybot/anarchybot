<script lang="ts">
  import { atIt } from '../conversation/describe'
  import { underWay } from '../flows/under-way'
  import RunProgress from '../flows/RunProgress.svelte'
  import { useApp } from '../lib/app.svelte'

  import type { Agent, Workspace } from '../lib/protocol'
  import { conversationHref } from '../lib/route'
  import { STATE_TINTS } from '../lib/state'
  import { t } from '../lib/page-texts'
  import Bot from '../ui/Bot.svelte'

  /** A bot that works, or waits for the person. */
  type Props = { workspace: Workspace; agent: Agent }
  let { workspace, agent }: Props = $props()

  const app = useApp()
  const state = $derived(app.stateOf(agent.id))

  const conversationId = $derived(
    workspace.requests.find((one) => one.agentId === agent.id)?.conversationId ??
      workspace.live.find((one) => one.activity.agentId === agent.id)?.conversationId,
  )
  const title = $derived(workspace.conversations.find((one) => one.id === conversationId)?.title)
  const run = $derived(workspace.runs?.find((one) => one.conversationId === conversationId && underWay(one).some((step) => step.agentId === agent.id)))
  const line = $derived((state !== 'waiting' && atIt(workspace, agent.id)) || t.botState[state])
</script>

<a class="flex h-full flex-col gap-3 rounded-3xl surface p-4" href={conversationId ? conversationHref(conversationId) : undefined}>
  <span class="flex items-center gap-3">
    <Bot {agent} size={48} {state} />
    <span class="flex min-w-0 flex-1 flex-col">
      <span class="truncate text-15 leading-5 font-semibold">{title ?? agent.name}</span>
      <span class={['truncate text-13', STATE_TINTS[state]]}><span class="sr-only">{agent.name}. </span>{line}</span>
    </span>
  </span>
  <!-- Only a flow says how much is left. -->
  {#if run}<RunProgress {run} tone={state === 'waiting' ? 'bg-orange' : 'bg-green'} />{/if}
</a>
