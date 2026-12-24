<script lang="ts">
  import type { Snippet } from 'svelte'
  import type { FlowRun, Workspace } from '../lib/protocol'
  import { t } from '../lib/page-texts'
  import Icon from '../ui/Icon.svelte'
  import { takesBot } from './drag'
  import { layOut, NODE_HEIGHT, NODE_WIDTH, PILL_HEIGHT, type Wire } from './layout'
  import { canBeside, groupsOf, type Step } from './path'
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
    /** A bot let go under a step, to work at once with it. */
    onbeside?: (agentId: string, index: number) => void
    /** Stands over the first step: how the path begins. */
    start?: Snippet
  }
  let { workspace, steps, run, chosen, onchoose, onput, onbeside, start }: Props = $props()

  /** From the first step to what stands over it, and how tall that is. */
  const START_GAP = 14
  const START_HEIGHT = 44

  const said = saying(() => ({ workspace, steps, run }))
  const drawn = $derived(layOut(steps))
  const together = $derived(new Set(groupsOf(steps).map((group) => group.from)))
  const gone = ({ from, to }: Wire) => from.every((step) => run?.steps[step]?.state === 'done') && to.some((step) => !['next', 'notTaken'].includes(run?.steps[step]?.state ?? 'next'))
  const takes = (after?: number) => (onput ? takesBot((agentId) => onput(agentId, after)) : undefined)
</script>

<!-- The path from left to right; it scrolls when it does not fit, with the keys too. -->
<!-- svelte-ignore a11y_no_noninteractive_tabindex -->
<div class="absolute inset-0 overflow-auto" role="region" aria-label={t.flows.path} tabindex="0" {@attach takes()}>
  <div class="relative" style:width="{drawn.width}px" style:height="{drawn.height}px">
    <!-- The boxes of steps that begin at once. What is in them is said by the way that leads there. -->
    {#each drawn.boxes as box (box.x)}
      <div
        class="absolute rounded-[36px] border-[1.5px] border-outline bg-field pt-3.5 text-center text-13 font-semibold text-muted"
        style:left="{box.x}px"
        style:top="{box.y}px"
        style:width="{box.width}px"
        style:height="{box.height}px"
        aria-hidden="true"
      >
        {t.flows.atOnce}
      </div>
    {/each}
    <svg class="pointer-events-none absolute inset-0" width={drawn.width} height={drawn.height} fill="none" stroke-width="3" stroke-linecap="round" aria-hidden="true">
      {#each drawn.wires as wire (`${wire.from}-${wire.to}`)}
        <path d={wire.d} class={gone(wire) ? 'stroke-green' : 'stroke-outline'} />
      {/each}
      {#each drawn.loops as loop (loop.from)}
        <path d={loop.d} class="stroke-orange" />
      {/each}
      {#if start && drawn.spots[0]}
        <path d="M{drawn.spots[0].x + NODE_WIDTH / 2} {drawn.spots[0].y - START_GAP}V{drawn.spots[0].y}" class="stroke-outline" />
      {/if}
    </svg>
    {#if start && drawn.spots[0]}
      <div class="absolute" style:left="{drawn.spots[0].x}px" style:top="{drawn.spots[0].y - START_GAP - START_HEIGHT}px" style:width="{NODE_WIDTH}px">{@render start()}</div>
    {/if}
    <ol>
      {#each steps as step, index (index)}
        <li class="absolute" style:left="{drawn.spots[index]!.x}px" style:top="{drawn.spots[index]!.y}px" style:width="{NODE_WIDTH}px" {@attach takes(index)}>
          <StepNode {step} number={index + 1} said={said(index)} chosen={chosen === index} onchoose={() => onchoose(index)} />
          {#if step.ways.length > 0}
            <span class="sr-only">{t.flows.leads(step.ways.map((way) => [way.if, way.to + 1]), together.has(index))}</span>
          {/if}
          {#if step.back}<span class="sr-only">{t.flows.sendsBack(step.back.to + 1, step.back.times)}</span>{/if}
        </li>
        {#if onbeside && canBeside(steps, index)}
          <li
            class="absolute h-7.5 rounded-full"
            style:left="{drawn.spots[index]!.x}px"
            style:top="{drawn.spots[index]!.y + NODE_HEIGHT}px"
            style:width="{NODE_WIDTH}px"
            aria-hidden="true"
            {@attach takesBot((agentId) => onbeside(agentId, index))}
          ></li>
        {/if}
      {/each}
    </ol>
    {#each drawn.loops as loop (loop.from)}
      <span
        class="absolute flex -translate-x-1/2 items-center gap-1.5 rounded-full bg-orange-soft px-3.5 text-13 font-medium whitespace-nowrap text-orange-ink"
        style:left="{loop.x}px"
        style:top="{loop.y}px"
        style:height="{PILL_HEIGHT}px"
        aria-hidden="true"
      >
        <Icon name="retry" size={14} />{t.flows.goesBack(loop.times)}
      </span>
    {/each}
  </div>
</div>
