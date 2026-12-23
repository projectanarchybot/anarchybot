<script lang="ts">
  import type { FlowRun } from '../lib/protocol'
  import Segments from '../ui/Segments.svelte'
  import { markOf } from './flow'

  /** `tone` is the colour of the state of whoever does the step: what was reached is filled with it. */
  type Props = { run: FlowRun; tone?: string }
  let { run, tone = 'bg-green' }: Props = $props()

  const lit = $derived(
    run.steps.map((_, index) => {
      const mark = markOf(run, index)
      return mark === 'done' || (mark === 'now' && run.state === 'running')
    }),
  )
</script>

<Segments {lit} {tone} />
