<script lang="ts">
  import { useApp } from '../lib/app.svelte'
  import { choosable } from '../lib/agents'
  import { now } from '../lib/clock.svelte'
  import type { Flow, Routine, Workspace } from '../lib/protocol'
  import { flowHref } from '../lib/route'
  import { progressOf } from './path'
  import { t } from '../lib/page-texts'
  import { standing } from '../routines/words'
  import BotStack from '../ui/BotStack.svelte'
  import NoBot from '../ui/NoBot.svelte'
  import Tag from '../ui/Tag.svelte'

  type Props = { workspace: Workspace; flows: Flow[]; routines: Routine[]; selected?: string }
  let { workspace, flows, routines, selected }: Props = $props()

  const app = useApp()

  function about(flow: Flow, routine: Routine | undefined): string {
    const waits = flow.steps.filter((step) => step.wait).length
    const more = routine ? t.flows.byRoutine(routine.name) : waits > 0 ? t.flows.waits(waits) : ''
    const steps = t.flows.steps(flow.steps.length)
    return more ? `${steps}, ${more}` : steps
  }
</script>

<ul class="flex flex-col gap-2 max-mid:gap-2.5">
  {#each flows as flow (flow.id)}
    {const current = $derived(flow.id === selected)}
    {const routine = $derived(routines.find((one) => one.flowId === flow.id && one.on))}
    {const run = $derived(workspace.runs?.find((one) => one.flowId === flow.id && one.state === 'running' && !one.batch))}
    <li class={['rounded-[20px] max-mid:surface', current ? 'bg-field' : 'mid:hover:bg-field/60']}>
      <a href={flowHref(flow.id)} class="flex min-h-19 items-center gap-3.5 rounded-[20px] px-3.5 py-3" aria-current={current ? 'page' : undefined}>
        <BotStack agents={app.agentsOf([...new Set(flow.steps.flatMap((step) => step.agentId || []))])} size={32} />
        <span class="flex min-w-0 flex-1 flex-col">
          <span class="truncate text-15 font-semibold">{flow.name}</span>
          <span class="truncate text-13 text-muted">{about(flow, routine)}</span>
        </span>
        {#if flow.proposed}
          <Tag tone="blue">{t.flows.proposed}</Tag>
        {:else if flow.paused && !run}
          <Tag tone="orange">{t.flows.paused}</Tag>
        {:else if run?.waiting}
          <Tag tone="orange">{t.flows.waiting}</Tag>
        {:else if run}
          <span class="flex flex-none items-center gap-1.5 text-13 font-medium text-green-ink">
            <span class="size-2 rounded-full bg-green"></span>{t.flows.atStep(...progressOf(run))}
          </span>
        {:else if routine}
          <span class="flex-none text-13 text-muted">{standing(routine, now())}</span>
        {/if}
      </a>
    </li>
  {:else}
    {#if choosable(workspace.agents).length === 0}
      <li><NoBot /></li>
    {:else}
      <li class="flex flex-col items-start gap-3 rounded-[26px] border border-line bg-card p-6">
        <p class="text-muted">{t.flows.none}</p>
      </li>
    {/if}
  {/each}
</ul>
