<script lang="ts">
  import type { FlowRun } from '../lib/protocol'
  import { markOf } from './flow'

  type Props = { run: FlowRun }
  let { run }: Props = $props()
</script>

<div class="flex gap-1" aria-hidden="true">
  {#each run.steps as _, index (index)}
    {const mark = $derived(markOf(run, index))}
    <span class={['h-1.5 flex-1 rounded-full', mark === 'done' ? 'bg-green' : mark === 'now' && run.state === 'running' ? 'bg-green/50' : 'bg-field']}></span>
  {/each}
</div>
