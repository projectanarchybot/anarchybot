<script lang="ts">
  import type { Snippet } from 'svelte'
  import type { FlowRun, Workspace } from '../lib/protocol'
  import { t } from '../lib/page-texts'
  import { stepName } from './flow'
  import type { Step } from './path'
  import StepNode from './StepNode.svelte'
  import { saying } from './saying'

  type Props = {
    workspace: Workspace
    steps: Step[]
    run?: FlowRun
    chosen?: number
    onchoose: (index: number) => void
    /** Opens under the chosen step. */
    panel: Snippet<[number]>
  }
  let { workspace, steps, run, chosen, onchoose, panel }: Props = $props()

  const said = saying(() => ({ workspace, steps, run }))
</script>

<!-- A phone has no room for the path: a list from top to bottom. -->
<ol class="flex flex-col gap-2.5" aria-label={t.flows.path}>
  {#each steps as step, index (index)}
    <li class="flex flex-col gap-2">
      <StepNode {step} number={index + 1} said={said(index)} chosen={chosen === index} row onchoose={() => onchoose(index)} />
      {#if step.ways.length > 1}
        <ul class="flex flex-col pl-4 text-13 text-muted">
          {#each step.ways as way (way.to)}
            <li>{way.if}: {stepName(steps[way.to]!, t.flows.unnamed(way.to + 1))}</li>
          {/each}
        </ul>
      {/if}
      {#if chosen === index}{@render panel(index)}{/if}
    </li>
  {/each}
</ol>
