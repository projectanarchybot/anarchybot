<script lang="ts">
  import type { Snippet } from 'svelte'
  import { now } from '../lib/clock.svelte'
  import type { Flow, FlowRun, Routine } from '../lib/protocol'
  import { flowHref } from '../lib/route'
  import { t } from '../lib/page-texts'
  import { flowStanding } from './words'

  type Props = {
    flows: Flow[]
    runOf: (flow: Flow) => FlowRun | undefined
    routineOf: (flow: Flow) => Routine | undefined
    selected?: string
    /** What stands at the end of the row, out of what scrolls. */
    children?: Snippet
  }
  let { flows, runOf, routineOf, selected, children }: Props = $props()
</script>

<div class="flex flex-none items-start">
  <nav class="flex min-w-0 flex-1 gap-2 overflow-x-auto px-7 pt-0.5 pb-4" aria-label={t.flows.title}>
    {#each flows as flow (flow.id)}
      {const current = $derived(flow.id === selected)}
      {const said = $derived(flowStanding(flow, runOf(flow), routineOf(flow), now()))}
      <a
        href={flowHref(flow.id)}
        class={['flex h-12 flex-none items-center gap-2.5 rounded-full border px-4.5', current ? 'border-transparent bg-field' : 'border-line']}
        aria-current={current ? 'page' : undefined}
      >
        <span class="max-w-60 truncate font-semibold">{flow.name}</span>
        <span class={['text-13 font-medium tabular-nums', said.tone]}>{said.text}</span>
      </a>
    {/each}
  </nav>
  {#if children}<div class="flex-none pt-1 pr-7 empty:hidden">{@render children()}</div>{/if}
</div>
