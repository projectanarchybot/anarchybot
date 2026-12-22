<script lang="ts">
  import { useApp } from '../lib/app.svelte'
  import { duration } from '../lib/format'
  import type { FlowRun } from '../lib/protocol'
  import { t } from '../lib/page-texts'
  import AgentBadge from '../ui/AgentBadge.svelte'
  import Button from '../ui/Button.svelte'
  import Icon from '../ui/Icon.svelte'

  type Props = { run: FlowRun }
  let { run }: Props = $props()

  const app = useApp()
  const going = $derived(run.state === 'running')

  function mark(index: number): 'done' | 'now' | 'later' {
    if (index < run.step) return 'done'
    return index === run.step ? 'now' : 'later'
  }

  function about(step: FlowRun['steps'][number], index: number): { text: string; tone: string } {
    switch (mark(index)) {
      case 'done':
        return { text: step.tookMs === undefined ? t.flows.done : duration(step.tookMs), tone: 'text-muted' }
      case 'now':
        if (!going) return { text: run.state === 'failed' ? t.flows.failed : t.flows.stopped, tone: 'text-red-ink' }
        return run.waiting ? { text: t.flows.waiting, tone: 'text-orange-ink' } : { text: t.flows.now, tone: 'text-green-ink' }
      default:
        return step.wait ? { text: t.flows.before, tone: 'text-orange-ink' } : { text: t.flows.later, tone: 'text-muted' }
    }
  }

  // A refusal is already logged by the connection, and the card stays as it was.
  const stop = () => void app.ask({ type: 'stopFlow', runId: run.id }).catch(() => {})
</script>

<section class="card flex-none" aria-label={run.name}>
  <header class="flex items-center gap-2">
    <h2 class="min-w-0 flex-1 truncate text-15 font-semibold">{run.name}</h2>
    <span class="text-13 text-muted tabular-nums">{t.flows.of(run.step + 1, run.steps.length)}</span>
  </header>
  <div class="flex gap-1" aria-hidden="true">
    {#each run.steps as _, index (index)}
      <span class={['h-1.5 flex-1 rounded-full', mark(index) === 'done' ? 'bg-green' : mark(index) === 'now' && going ? 'bg-green/50' : 'bg-field']}></span>
    {/each}
  </div>
  <ol class="flex flex-col gap-2.5">
    {#each run.steps as step, index (index)}
      {const agent = $derived(app.agent(step.agentId ?? ''))}
      {const said = $derived(about(step, index))}
      <li class="flex items-center gap-2.5">
        <span
          class={[
            'flex size-5 flex-none items-center justify-center rounded-full',
            mark(index) === 'done' ? 'bg-green text-white' : mark(index) === 'now' ? 'border-2 border-green' : 'border-2 border-line',
          ]}
          aria-hidden="true"
        >
          {#if mark(index) === 'done'}<Icon name="check" size={13} />{/if}
        </span>
        <AgentBadge {agent} size={28} />
        <span class="flex min-w-0 flex-1 flex-col">
          <span class="truncate leading-5 font-medium" title={step.task}>{step.task}</span>
          <span class={['text-12', said.tone]}>{agent.name}, {said.text}</span>
        </span>
      </li>
    {/each}
  </ol>
  {#if going && app.participates}<Button class="h-10" onclick={stop}>{t.flows.stop}</Button>{/if}
</section>
