<script lang="ts">
  import type { FlowRun } from '../lib/protocol'
  import { markOf } from './flow'

  /** `tone` is the colour of the state of whoever does the step: what was reached is filled with it. */
  type Props = { run: FlowRun; tone?: string }
  let { run, tone = 'bg-green' }: Props = $props()
</script>

<div class="flex gap-[3px]" aria-hidden="true">
  {#each run.steps as _, index (index)}
    {const mark = $derived(markOf(run, index))}
    <span class={['h-1.5 flex-1 rounded-full', mark === 'done' || (mark === 'now' && run.state === 'running') ? tone : 'bg-line']}></span>
  {/each}
</div>
