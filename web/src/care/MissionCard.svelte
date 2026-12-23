<script lang="ts">
  import { stepName } from '../flows/flow'
  import { useApp } from '../lib/app.svelte'
  import { t } from '../lib/page-texts'
  import type { FlowRun, RunStep } from '../lib/protocol'
  import Bot from '../ui/Bot.svelte'
  import Button from '../ui/Button.svelte'
  import Icon from '../ui/Icon.svelte'

  /** A mission of several days: a flow where the person decides along the way. */
  type Props = { run: FlowRun; onsee: () => void }
  let { run, onsee }: Props = $props()

  const app = useApp()
  const current = $derived(run.steps[run.step])
  const theirs = $derived(run.waiting || (current !== undefined && current.agentId === undefined))
  /** The bot that leads it: the first one with a step. */
  const lead = $derived(app.agent(run.steps.find((one) => one.agentId !== undefined)?.agentId ?? ''))
  const status = $derived(run.paused ? t.teamCare.held : theirs ? t.teamCare.awaits : t.teamCare.going)

  const who = (step: RunStep) => (step.agentId === undefined ? t.teamCare.you : app.agent(step.agentId).name)
  const day = (at: number) => new Intl.DateTimeFormat(t.language, { weekday: 'long' }).format(at)

  function detail(step: RunStep, index: number): string {
    if (index === run.step && step.agentId === undefined) return t.teamCare.yourTurn
    return step.doneAt === undefined ? who(step) : `${who(step)}, ${day(step.doneAt)}`
  }
</script>

<section class="flex flex-none flex-col gap-3 rounded-3xl surface p-5" aria-label={t.teamCare.mission(run.name)}>
  <header class="flex items-center gap-3">
    <Bot agent={lead} size={44} state={theirs ? 'waiting' : 'working'} />
    <div class="min-w-0 flex-1">
      <h2 class="text-16 leading-[22px] font-semibold [overflow-wrap:anywhere]">{run.name}</h2>
      <p class={['text-13 leading-[18px]', theirs && !run.paused ? 'font-medium text-orange-ink' : 'text-muted']} role="status">{status}</p>
    </div>
    {#if app.participates}
      <Button class="h-11 px-4" onclick={() => void app.ask({ type: 'pauseRun', runId: run.id, paused: !run.paused })}>
        {run.paused ? t.teamCare.go : t.teamCare.pause}
      </Button>
    {/if}
  </header>
  <ol class="flex flex-col">
    {#each run.steps as step, index (index)}
      {const now = $derived(index === run.step)}
      {const yours = $derived(now && theirs)}
      <li class="flex min-h-13 items-center gap-3" aria-current={now ? 'step' : undefined}>
        {#if step.state === 'done'}
          <span class="flex size-6 flex-none items-center justify-center rounded-full bg-green text-white"><Icon name="check" size={14} /></span>
        {:else if now}
          <span class={['flex size-6 flex-none items-center justify-center rounded-full border-2', yours ? 'border-orange' : 'border-green']}>
            <span class={['size-2 rounded-full', yours ? 'bg-orange' : 'bg-green']}></span>
          </span>
        {:else}
          <span class="size-6 flex-none rounded-full border-[1.5px] border-outline"></span>
        {/if}
        <span class="flex min-w-0 flex-1 flex-col">
          <span class={['truncate leading-5', now ? 'font-semibold' : 'font-medium', step.state !== 'done' && !now && 'text-muted']}>
            {stepName(step, '')}
          </span>
          <span class={['truncate text-13 leading-[18px]', yours ? 'text-orange-ink' : 'text-muted']}>{detail(step, index)}</span>
        </span>
      </li>
    {/each}
  </ol>
  {#if theirs && current}
    <Button look="strong" class="h-11 w-full px-4" onclick={onsee}>{stepName(current, '')}</Button>
  {/if}
</section>
