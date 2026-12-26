<script lang="ts">
  import { useApp } from '../lib/app.svelte'
  import { now } from '../lib/clock.svelte'
  import { duration, usd } from '../lib/format'
  import type { Run, RunStatus } from '../lib/protocol'
  import { conversationHref } from '../lib/route'
  import { t } from '../lib/page-texts'
  import { moment } from './words'

  type Props = { runs: Run[] }
  let { runs }: Props = $props()

  const app = useApp()

  const DOTS: Record<RunStatus, string> = {
    queued: 'bg-outline',
    running: 'bg-blue',
    waiting: 'bg-orange',
    done: 'bg-green',
    stopped: 'bg-outline',
    failed: 'bg-red',
    limit: 'bg-orange',
    paused: 'bg-orange',
  }

  function outcome({ status, tookMs, spentUsd, quiet }: Run): string {
    if (quiet) return t.routinesPage.quiet
    if (status !== 'done' || tookMs === undefined) return t.routinesPage.status[status]
    return spentUsd === undefined ? duration(tookMs) : `${duration(tookMs)}, ${usd(spentUsd)}`
  }
</script>

<ul class="flex flex-col">
  {#each runs as run (run.messageId)}
    <li>
      <!-- A quiet one left nothing to be opened. -->
      <svelte:element this={run.quiet ? 'p' : 'a'} class="flex min-h-9 items-center gap-2.5 text-13" href={run.quiet ? undefined : conversationHref(run.conversationId)}>
        <span class={['size-2 flex-none rounded-full', DOTS[run.status]]}></span>
        <span class="flex-1">{moment(run.at, now())}{run.agentId ? `, ${app.agent(run.agentId).name}` : ''}</span>
        <span class="text-muted tabular-nums">{outcome(run)}</span>
      </svelte:element>
    </li>
  {/each}
</ul>
