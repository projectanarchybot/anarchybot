<script lang="ts">
  import { useApp } from '../lib/app.svelte'
  import { conversationWith } from '../lib/agents'
  import type { Agent, Workspace } from '../lib/protocol'
  import { arrange } from './arrange'
  import BotContact from './BotContact.svelte'

  type Props = { workspace: Workspace; agent: Agent; pinned: boolean }
  let { workspace, agent, pinned }: Props = $props()

  const app = useApp()
  const moves = $derived(agent.id !== app.assistantId)
</script>

<li class="relative flex flex-col gap-0.5" data-arrange={moves ? agent.id : undefined} data-pinned={pinned ? '' : undefined}>
  <BotContact {workspace} {agent} {pinned} />
  {#if moves}
    {#await arrange() then { default: Arrange }}<Arrange kind="bot" id={agent.id} name={agent.name} conversationId={conversationWith(workspace, agent.id)?.id} />{/await}
  {/if}
</li>
