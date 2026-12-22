<script lang="ts">
  import { stripOf } from '../flows/flow'
  import { useApp } from '../lib/app.svelte'
  import type { FlowRun } from '../lib/protocol'
  import { t } from '../lib/page-texts'
  import Button from '../ui/Button.svelte'
  import Strip from '../ui/Strip.svelte'

  /** Where the flow of a conversation is, step by step, under its title. */
  type Props = { run: FlowRun }
  let { run }: Props = $props()

  const app = useApp()
  const going = $derived(run.state === 'running')
  const state = $derived(
    going ? (run.waiting ? t.flows.waiting : t.flows.now) : run.state === 'failed' ? t.flows.failed : t.flows.stopped,
  )

  // A refusal is already logged by the connection, and the strip stays as it was.
  const stop = () => void app.ask({ type: 'stopFlow', runId: run.id }).catch(() => {})
</script>

<section class="flex flex-none flex-col gap-3 px-6 py-3 border-b border-line" aria-label={run.name}>
  <div class="flex items-center gap-3">
    <h2 class="min-w-0 truncate text-15 font-semibold">{run.name}</h2>
    <p class="flex-1 text-13 text-muted tabular-nums">{t.flows.of(run.step + 1, run.steps.length)}, {state}</p>
    {#if going && app.participates}<Button class="h-11 px-4" onclick={stop}>{t.flows.stop}</Button>{/if}
  </div>
  <Strip items={stripOf(run, (id) => app.agent(id), t.homePage.you, t.homePage.approves)} label={run.name} />
</section>
