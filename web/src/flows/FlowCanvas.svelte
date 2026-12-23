<script lang="ts">
  import type { FlowRun, Workspace } from '../lib/protocol'
  import { t } from '../lib/page-texts'
  import { takesBot } from './drag'
  import { layOut, NODE_WIDTH } from './layout'
  import type { Step } from './path'
  import StepNode from './StepNode.svelte'
  import { saying } from './saying'

  type Props = {
    workspace: Workspace
    steps: Step[]
    run?: FlowRun
    chosen?: number
    onchoose: (index: number) => void
    /** A bot let go on a step, or on the path itself. Absent for what may not be changed. */
    onput?: (agentId: string, after?: number) => void
  }
  let { workspace, steps, run, chosen, onchoose, onput }: Props = $props()

  const said = saying(() => ({ workspace, steps, run }))
  const drawn = $derived(layOut(steps))
  const gone = (from: number, to: number) => run?.steps[from]?.state === 'done' && ['done', 'doing', 'waiting'].includes(run.steps[to]?.state ?? '')
  const takes = (after?: number) => (onput ? takesBot((agentId) => onput(agentId, after)) : undefined)
</script>

<!-- The path from left to right; it scrolls when it does not fit, with the keys too. -->
<!-- svelte-ignore a11y_no_noninteractive_tabindex -->
<div class="absolute inset-0 overflow-auto" role="region" aria-label={t.flows.path} tabindex="0" {@attach takes()}>
  <div class="relative" style:width="{drawn.width}px" style:height="{drawn.height}px">
    <svg class="absolute inset-0" width={drawn.width} height={drawn.height} aria-hidden="true">
      {#each drawn.wires as wire (`${wire.from}-${wire.to}`)}
        <path d={wire.d} fill="none" stroke-width="3" stroke-linecap="round" class={gone(wire.from, wire.to) ? 'stroke-green' : 'stroke-outline'} />
      {/each}
    </svg>
    <ol>
      {#each steps as step, index (index)}
        <li class="absolute" style:left="{drawn.spots[index]!.x}px" style:top="{drawn.spots[index]!.y}px" style:width="{NODE_WIDTH}px" {@attach takes(index)}>
          <StepNode {step} number={index + 1} said={said(index)} chosen={chosen === index} onchoose={() => onchoose(index)} />
          {#if step.ways.length > 0}
            <span class="sr-only">{t.flows.leads(step.ways.map((way) => [way.if, way.to + 1]))}</span>
          {/if}
        </li>
      {/each}
    </ol>
  </div>
</div>
