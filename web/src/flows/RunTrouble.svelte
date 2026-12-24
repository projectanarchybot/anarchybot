<script lang="ts">
  import { useApp } from '../lib/app.svelte'
  import type { FlowRun, RunQuestion } from '../lib/protocol'
  import { t } from '../lib/page-texts'
  import Bot from '../ui/Bot.svelte'
  import Button from '../ui/Button.svelte'
  import { stepName } from './flow'

  /** A step that failed or is past its deadline, and what the person may do with it. */
  type Props = { run: FlowRun }
  let { run }: Props = $props()

  const app = useApp()
  const at = $derived.by(() => {
    const failed = run.steps.findIndex((step) => step.state === 'failed')
    return failed < 0 ? run.steps.findIndex((step) => step.late) : failed
  })
  const step = $derived(run.steps[at])
  const failed = $derived(step?.state === 'failed')
  // Only the step of a bot fails or is late.
  const agent = $derived(app.agent(step?.agentId ?? ''))
  const heir = $derived(step?.heir ? app.agent(step.heir) : undefined)

  // A refusal is already logged by the connection, and the step stays as it was.
  const mend = (how: Extract<RunQuestion, { type: 'mendStep' }>['mend']) => void app.ask({ type: 'mendStep', runId: run.id, step: at, mend: how }).catch(() => {})
</script>

{#if step}
  {const name = $derived(stepName(step, t.flows.unnamed(at + 1)))}
  <section class={['flex flex-none flex-col gap-3.5 rounded-3xl border-[1.5px] bg-panel p-5', failed ? 'border-red' : 'border-orange']} aria-label={name}>
    <div class="flex items-start gap-3">
      <Bot {agent} size={44} state={failed ? 'waiting' : 'working'} />
      <div class="flex min-w-0 flex-1 flex-col" role="status">
        <h2 class="text-16 font-semibold">{failed || !step.deadline ? t.flows.failedTitle(name) : t.flows.lateTitle(name, step.deadline.minutes)}</h2>
        <p class="text-13 text-muted">
          {#if failed}
            {[step.why && t.flows.why[step.why], step.tried && t.flows.triedAgain(agent.name)].filter(Boolean).join(' ')}
          {:else}
            {t.flows.stillAt(agent.name)}
          {/if}
        </p>
      </div>
    </div>
    {#if app.participates}
      {#if failed}
        <!-- A long name of a bot takes both buttons to a line of their own. -->
        <div class="flex flex-wrap gap-2">
          <Button look="strong" class="h-11 grow px-2.5 whitespace-nowrap" onclick={() => mend({ how: 'again' })}>{t.flows.again}</Button>
          {#if heir}
            <Button class="h-11 grow px-2.5 whitespace-nowrap" title={t.flows.passTo(heir.name)} onclick={() => mend({ how: 'hand', agentId: heir.id })}>{t.flows.otherBot}</Button>
          {/if}
        </div>
        <Button look="quiet" class="h-10 self-center px-4" onclick={() => mend({ how: 'skip' })}>{t.flows.skip}</Button>
      {:else}
        <div class="flex flex-wrap gap-2">
          <Button look="strong" class="h-11 grow px-2.5 whitespace-nowrap" onclick={() => mend({ how: 'more' })}>{t.flows.oneMoreHour}</Button>
          {#if heir}
            <Button class="h-11 grow px-2.5 whitespace-nowrap" onclick={() => mend({ how: 'hand', agentId: heir.id })}>{t.flows.passTo(heir.name)}</Button>
          {/if}
        </div>
      {/if}
    {/if}
  </section>
{/if}
