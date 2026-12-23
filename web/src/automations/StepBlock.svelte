<script lang="ts">
  import { useApp } from '../lib/app.svelte'
  import { t } from '../lib/page-texts'
  import type { AutomationPlan, Workspace } from '../lib/protocol'
  import BotOptions from '../ui/BotOptions.svelte'
  import Select from '../ui/Select.svelte'
  import Block from './Block.svelte'
  import Word from './Word.svelte'

  type Props = { draft: AutomationPlan; at: number; workspace: Workspace }
  let { draft, at, workspace }: Props = $props()

  const app = useApp()
  const words = $derived(t.automations)
  const step = $derived(draft.steps[at]!)
  const agent = $derived(step.agentId ? app.agent(step.agentId) : undefined)

  const items = $derived([
    { name: step.wait ? words.noWait : words.wait, chosen: () => (step.wait = !step.wait) },
    ...(at > 0 ? [{ name: words.moveUp, chosen: () => draft.steps.splice(at - 1, 2, step, draft.steps[at - 1]!) }] : []),
    ...(draft.steps.length > 1 ? [{ name: words.removeStep, chosen: () => draft.steps.splice(at, 1) }] : []),
  ])
</script>

<Block label={words.then} tone="green" icon="users" {agent} {items}>
  <Select look="word" aria-label={words.bot} value={step.agentId} onchoose={(id) => (step.agentId = id)}>
    <BotOptions agents={workspace.agents} chosen={step.agentId} />
  </Select>
  <Word aria-label={words.task} placeholder={words.taskHint} required bind:value={step.task} />
  {#if step.wait}<span class="basis-full text-13 text-muted">{words.afterAsking}</span>{/if}
</Block>
