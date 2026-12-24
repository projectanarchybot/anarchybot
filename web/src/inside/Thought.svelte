<script lang="ts">
  import Steps from '../conversation/Steps.svelte'
  import { duration } from '../lib/format'
  import { t } from '../lib/page-texts'
  import type { AnswerTimes, Step } from '../lib/protocol'
  import Happened from './Happened.svelte'

  /** How long an answer took, which opens what was done in it. */
  let { tookMs, steps, spent }: { tookMs: number; steps: Step[]; spent?: AnswerTimes } = $props()

  let opened = $state(false)
</script>

<Happened icon="clock" text={t.inside.thought} strong={duration(tookMs)} {opened} onclick={() => (opened = !opened)} />
{#if opened}<Steps {steps} {spent} opened />{/if}
